//! Thread-safe wake signal bridging tray/hotkey/scanner threads with both active
//! `egui::Context` frames and the sleeping system-tray wait loop.

use std::sync::mpsc::{self, Receiver, SyncSender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eframe::egui;
use tracing::warn;

#[cfg(not(windows))]
use std::sync::mpsc::RecvTimeoutError;

#[derive(Clone)]
pub struct UiWakeSignal {
    ctx: Arc<Mutex<Option<egui::Context>>>,
    tx: SyncSender<()>,
    #[cfg(windows)]
    win_event: Option<Arc<win32_wake::Win32WakeEvent>>,
}

pub struct UiWakeReceiver {
    rx: Receiver<()>,
    #[cfg(windows)]
    win_event: Option<Arc<win32_wake::Win32WakeEvent>>,
}

impl UiWakeSignal {
    pub fn channel() -> (Self, UiWakeReceiver) {
        let (tx, rx) = mpsc::sync_channel(1);
        #[cfg(windows)]
        let win_event = match win32_wake::Win32WakeEvent::new_auto_reset() {
            Ok(ev) => Some(Arc::new(ev)),
            Err(err) => {
                warn!(
                    error = %err,
                    "Failed to create Win32 wake event; tray wait will pump messages with polling"
                );
                None
            }
        };

        (
            Self {
                ctx: Arc::new(Mutex::new(None)),
                tx,
                #[cfg(windows)]
                win_event: win_event.clone(),
            },
            UiWakeReceiver {
                rx,
                #[cfg(windows)]
                win_event,
            },
        )
    }

    pub fn set_egui_ctx(&self, new_ctx: Option<egui::Context>) {
        if let Ok(mut guard) = self.ctx.lock() {
            *guard = new_ctx;
        }
    }

    pub fn wake(&self) {
        if let Ok(guard) = self.ctx.lock() {
            if let Some(ref ctx) = *guard {
                ctx.request_repaint();
            }
        }
        let _ = self.tx.try_send(());
        #[cfg(windows)]
        if let Some(ref ev) = self.win_event {
            ev.signal();
        }
    }
}

impl UiWakeReceiver {
    /// Waits up to `timeout` for a wake signal while pumping main-thread Win32 messages
    /// on Windows so hidden helper HWNDs never appear hung to DWM.
    pub fn wait_timeout(&self, timeout: Duration) {
        #[cfg(windows)]
        {
            self.wait_timeout_windows(timeout);
        }

        #[cfg(not(windows))]
        {
            match self.rx.recv_timeout(timeout) {
                Ok(()) => self.drain_mpsc(),
                Err(RecvTimeoutError::Timeout) | Err(RecvTimeoutError::Disconnected) => {}
            }
        }
    }

    pub fn drain(&self) {
        self.drain_mpsc();
        #[cfg(windows)]
        if let Some(ref ev) = self.win_event {
            ev.reset();
        }
    }

    fn drain_mpsc(&self) {
        while self.rx.try_recv().is_ok() {}
    }

    #[cfg(windows)]
    fn wait_timeout_windows(&self, timeout: Duration) {
        if self.rx.try_recv().is_ok() {
            self.drain();
            let _ = win32_wake::pump_win32_messages();
            return;
        }

        let deadline = Instant::now() + timeout;
        loop {
            if win32_wake::pump_win32_messages() {
                return;
            }

            let remaining = deadline.saturating_duration_since(Instant::now());
            let Some(ref ev) = self.win_event else {
                if remaining.is_zero() {
                    return;
                }
                std::thread::sleep(remaining.min(Duration::from_millis(50)));
                if self.rx.try_recv().is_ok() {
                    self.drain_mpsc();
                    return;
                }
                continue;
            };

            let wait_ms = remaining.as_millis().min(u128::from(u32::MAX - 1)) as u32;
            match ev.wait_or_message(wait_ms) {
                win32_wake::WaitOutcome::EventSignaled => {
                    self.drain_mpsc();
                    return;
                }
                win32_wake::WaitOutcome::WindowMessage => {
                    // Loop back immediately to pump the queued Win32 messages.
                    if remaining.is_zero() {
                        let _ = win32_wake::pump_win32_messages();
                        return;
                    }
                }
                win32_wake::WaitOutcome::TimedOut => return,
                win32_wake::WaitOutcome::Failed(err) => {
                    warn!(
                        error = %err,
                        "MsgWaitForMultipleObjectsEx failed in tray loop; falling back to short sleep"
                    );
                    if !remaining.is_zero() {
                        std::thread::sleep(remaining.min(Duration::from_millis(50)));
                    }
                    return;
                }
            }
        }
    }
}

#[cfg(windows)]
mod win32_wake {
    use tracing::warn;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_FAILED, WAIT_OBJECT_0, WAIT_TIMEOUT};
    use windows::Win32::System::Threading::{CreateEventW, ResetEvent, SetEvent};
    use windows::Win32::UI::WindowsAndMessaging::{
        DispatchMessageW, MsgWaitForMultipleObjectsEx, PeekMessageW, TranslateMessage, MSG,
        MWMO_INPUTAVAILABLE, PM_REMOVE, QS_ALLINPUT, WM_QUIT,
    };

    const MAX_MESSAGES_PER_PASS: usize = 512;

    pub(super) enum WaitOutcome {
        EventSignaled,
        WindowMessage,
        TimedOut,
        Failed(windows::core::Error),
    }

    pub(super) struct Win32WakeEvent {
        handle: HANDLE,
    }

    // SAFETY: Win32 event handles are thread-safe kernel objects and may be signaled
    // from background hotkey/tray/scanner threads via `SetEvent`.
    unsafe impl Send for Win32WakeEvent {}
    unsafe impl Sync for Win32WakeEvent {}

    impl Drop for Win32WakeEvent {
        fn drop(&mut self) {
            if !self.handle.is_invalid() {
                let _ = unsafe { CloseHandle(self.handle) };
            }
        }
    }

    impl Win32WakeEvent {
        pub(super) fn new_auto_reset() -> windows::core::Result<Self> {
            let handle = unsafe { CreateEventW(None, false, false, PCWSTR::null()) }?;
            Ok(Self { handle })
        }

        pub(super) fn signal(&self) {
            if let Err(err) = unsafe { SetEvent(self.handle) } {
                warn!(error = %err, "Failed to signal Win32 tray wake event");
            }
        }

        pub(super) fn reset(&self) {
            let _ = unsafe { ResetEvent(self.handle) };
        }

        pub(super) fn wait_or_message(&self, timeout_ms: u32) -> WaitOutcome {
            let handles = [self.handle];
            let status = unsafe {
                MsgWaitForMultipleObjectsEx(
                    Some(&handles),
                    timeout_ms,
                    QS_ALLINPUT,
                    MWMO_INPUTAVAILABLE,
                )
            };

            if status == WAIT_OBJECT_0 {
                WaitOutcome::EventSignaled
            } else if status.0 == WAIT_OBJECT_0.0 + 1 {
                WaitOutcome::WindowMessage
            } else if status == WAIT_TIMEOUT {
                WaitOutcome::TimedOut
            } else if status == WAIT_FAILED {
                WaitOutcome::Failed(windows::core::Error::from_thread())
            } else {
                // Unexpected wait code (e.g. WAIT_ABANDONED_0); treat as timed out slice.
                WaitOutcome::TimedOut
            }
        }
    }

    /// Pumps queued Win32 messages on the calling thread. Returns `true` if `WM_QUIT` was seen.
    pub(super) fn pump_win32_messages() -> bool {
        let mut msg = MSG::default();
        let mut processed = 0usize;
        while processed < MAX_MESSAGES_PER_PASS
            && unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE) }.as_bool()
        {
            if msg.message == WM_QUIT {
                return true;
            }
            unsafe {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            processed += 1;
        }
        false
    }
}
