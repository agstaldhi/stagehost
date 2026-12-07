//! Application, header emblem, and Windows taskbar/system-tray icon loader from bundled assets.

use std::sync::{Arc, OnceLock};

use eframe::egui;

const ICON_PNG_BYTES: &[u8] = include_bytes!("../../../icon.png");

struct CachedIcons {
    window_icon: egui::IconData,
    tray_rgba_32: Vec<u8>,
}

fn load_cached_icons() -> Option<&'static CachedIcons> {
    static CACHE: OnceLock<Option<CachedIcons>> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            let decoded = eframe::icon_data::from_png_bytes(ICON_PNG_BYTES).ok()?;
            let window_rgba = downsample_rgba(&decoded.rgba, decoded.width, decoded.height, 64, 64);
            let tray_rgba_32 = downsample_rgba(&window_rgba, 64, 64, 32, 32);
            Some(CachedIcons {
                window_icon: egui::IconData {
                    rgba: window_rgba,
                    width: 64,
                    height: 64,
                },
                tray_rgba_32,
            })
        })
        .as_ref()
}

/// Returns the `ViewportBuilder::with_icon` payload for the target OS.
/// On Windows, returns an empty `IconData` sentinel that disables `eframe`'s `GetActiveWindow()`
/// `Lanczos3` re-encoder (without falling back to `egui`'s default logo) so `apply_native_window_icons`
/// can bind the embedded multi-DPI `stagehost.ico` resource directly to the window and taskbar.
pub fn viewport_icon_for_platform() -> Arc<egui::IconData> {
    #[cfg(windows)]
    {
        Arc::new(egui::IconData::default())
    }
    #[cfg(not(windows))]
    {
        Arc::new(
            load_cached_icons()
                .map(|c| c.window_icon.clone())
                .unwrap_or_default(),
        )
    }
}

/// Allocates (once per `egui::Context`) and paints the bundled application logo into `rect`.
/// Returns `true` when the logo texture is available and queued for painting.
pub fn paint_app_logo(ui: &egui::Ui, rect: egui::Rect) -> bool {
    let Some(tex_id) = app_logo_texture_id(ui.ctx()) else {
        return false;
    };
    if ui.is_rect_visible(rect) {
        // Trim transparent outer margin of `icon.png` while preserving 1:1 square aspect ratio.
        let uv = egui::Rect::from_min_max(egui::pos2(0.06, 0.08), egui::pos2(0.94, 0.96));
        ui.painter()
            .image(tex_id, rect, uv, egui::Color32::WHITE);
    }
    true
}

fn app_logo_texture_id(ctx: &egui::Context) -> Option<egui::TextureId> {
    let cache_id = egui::Id::unique("stagehost_bundled_app_logo_tex");
    if let Some(existing) = ctx.data_mut(|d| d.get_temp::<egui::TextureId>(cache_id)) {
        let still_allocated = ctx.tex_manager().read().meta(existing).is_some();
        if still_allocated {
            return Some(existing);
        }
    }

    let cached = load_cached_icons()?;
    let size = [
        cached.window_icon.width as usize,
        cached.window_icon.height as usize,
    ];
    let color_image =
        egui::ColorImage::from_rgba_unmultiplied(size, &cached.window_icon.rgba);
    let tex_id = ctx.tex_manager().write().alloc(
        "stagehost_app_logo".to_owned(),
        egui::ImageData::Color(Arc::new(color_image)),
        egui::TextureOptions::LINEAR,
    );
    ctx.data_mut(|d| d.insert_temp(cache_id, tex_id));
    Some(tex_id)
}

/// Alpha-weighted box filter preserving true edge chromaticity without dark transparent halos.
fn downsample_rgba(src: &[u8], src_w: u32, src_h: u32, dst_w: u32, dst_h: u32) -> Vec<u8> {
    if src_w == 0 || src_h == 0 || dst_w == 0 || dst_h == 0 {
        return Vec::new();
    }
    if src_w == dst_w && src_h == dst_h && src.len() >= (src_w * src_h * 4) as usize {
        return src[..(src_w * src_h * 4) as usize].to_vec();
    }
    let mut dst = vec![0u8; (dst_w * dst_h * 4) as usize];
    for dy in 0..dst_h {
        let y0 = (dy as u64 * src_h as u64 / dst_h as u64) as u32;
        let y1 = (((dy + 1) as u64 * src_h as u64 / dst_h as u64) as u32)
            .max(y0 + 1)
            .min(src_h);
        for dx in 0..dst_w {
            let x0 = (dx as u64 * src_w as u64 / dst_w as u64) as u32;
            let x1 = (((dx + 1) as u64 * src_w as u64 / dst_w as u64) as u32)
                .max(x0 + 1)
                .min(src_w);

            let mut sum_rgb_premul = [0u64; 3];
            let mut sum_alpha = 0u64;
            let mut count = 0u64;
            for sy in y0..y1 {
                for sx in x0..x1 {
                    let idx = ((sy * src_w + sx) * 4) as usize;
                    if idx + 3 < src.len() {
                        let a = u64::from(src[idx + 3]);
                        sum_rgb_premul[0] += u64::from(src[idx]) * a;
                        sum_rgb_premul[1] += u64::from(src[idx + 1]) * a;
                        sum_rgb_premul[2] += u64::from(src[idx + 2]) * a;
                        sum_alpha += a;
                        count += 1;
                    }
                }
            }
            let out_idx = ((dy * dst_w + dx) * 4) as usize;
            if count > 0 && sum_alpha > 0 {
                dst[out_idx] = ((sum_rgb_premul[0] + sum_alpha / 2) / sum_alpha).min(255) as u8;
                dst[out_idx + 1] =
                    ((sum_rgb_premul[1] + sum_alpha / 2) / sum_alpha).min(255) as u8;
                dst[out_idx + 2] =
                    ((sum_rgb_premul[2] + sum_alpha / 2) / sum_alpha).min(255) as u8;
                dst[out_idx + 3] = ((sum_alpha + count / 2) / count).min(255) as u8;
            }
        }
    }
    dst
}

/// Applies the embedded Win32 PE `RT_GROUP_ICON` (`#1`, `stagehost.ico`) directly to all `winit`
/// windows on the current UI thread so the Windows Taskbar, Alt+Tab switcher, and Task Manager
/// share the exact crisp multi-DPI application icon even on borderless windows and after tray restore.
#[cfg(windows)]
pub fn apply_native_window_icons() {
    use windows::core::{BOOL, PCWSTR};
    use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumThreadWindows, GetClassNameW, GetSystemMetrics, LoadImageW, SendMessageW, HICON,
        ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_DEFAULTCOLOR, LR_DEFAULTSIZE, LR_SHARED, SM_CXSMICON,
        SM_CYSMICON, WM_SETICON,
    };
    #[cfg(target_pointer_width = "64")]
    use windows::Win32::UI::WindowsAndMessaging::{SetClassLongPtrW, GCLP_HICON, GCLP_HICONSM};

    #[repr(C)]
    struct IconPair {
        big: HICON,
        small: HICON,
    }

    unsafe extern "system" fn apply_to_thread_window(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let mut class_buf = [0u16; 64];
        let len = unsafe { GetClassNameW(hwnd, &mut class_buf) };
        if len > 0 {
            let is_winit_window = class_buf[..len as usize]
                .iter()
                .copied()
                .eq("Window Class".encode_utf16());
            if is_winit_window && lparam.0 != 0 {
                let icons = unsafe { &*(lparam.0 as *const IconPair) };
                #[cfg(target_pointer_width = "64")]
                unsafe {
                    if !icons.big.is_invalid() {
                        SetClassLongPtrW(hwnd, GCLP_HICON, icons.big.0 as isize);
                    }
                    if !icons.small.is_invalid() {
                        SetClassLongPtrW(hwnd, GCLP_HICONSM, icons.small.0 as isize);
                    }
                }
                unsafe {
                    if !icons.big.is_invalid() {
                        let _ = SendMessageW(
                            hwnd,
                            WM_SETICON,
                            Some(WPARAM(ICON_BIG as usize)),
                            Some(LPARAM(icons.big.0 as isize)),
                        );
                    }
                    if !icons.small.is_invalid() {
                        let _ = SendMessageW(
                            hwnd,
                            WM_SETICON,
                            Some(WPARAM(ICON_SMALL as usize)),
                            Some(LPARAM(icons.small.0 as isize)),
                        );
                    }
                }
            }
        }
        BOOL(1)
    }

    let Ok(hmod) = (unsafe { GetModuleHandleW(None) }) else {
        return;
    };
    let hinstance = HINSTANCE(hmod.0);
    // Ordinal #1 matches `RT_GROUP_ICON` #1 embedded by `crates/ui-app/build.rs`.
    let res_id = PCWSTR(std::ptr::without_provenance::<u16>(1));

    let big_handle = unsafe {
        LoadImageW(
            Some(hinstance),
            res_id,
            IMAGE_ICON,
            64,
            64,
            LR_DEFAULTCOLOR | LR_SHARED,
        )
        .or_else(|_| {
            LoadImageW(
                Some(hinstance),
                res_id,
                IMAGE_ICON,
                0,
                0,
                LR_DEFAULTCOLOR | LR_DEFAULTSIZE | LR_SHARED,
            )
        })
    };

    let sm_w = unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16);
    let sm_h = unsafe { GetSystemMetrics(SM_CYSMICON) }.max(16);
    let small_handle = unsafe {
        LoadImageW(
            Some(hinstance),
            res_id,
            IMAGE_ICON,
            sm_w,
            sm_h,
            LR_DEFAULTCOLOR | LR_SHARED,
        )
    };

    let big_hicon = big_handle
        .map(|h| HICON(h.0))
        .ok()
        .or_else(create_tray_hicon)
        .unwrap_or_default();
    let small_hicon = small_handle
        .map(|h| HICON(h.0))
        .ok()
        .unwrap_or(big_hicon);

    if big_hicon.is_invalid() && small_hicon.is_invalid() {
        return;
    }

    let pair = IconPair {
        big: big_hicon,
        small: small_hicon,
    };
    let tid = unsafe { GetCurrentThreadId() };
    unsafe {
        let _ = EnumThreadWindows(
            tid,
            Some(apply_to_thread_window),
            LPARAM((&raw const pair) as isize),
        );
    }
}

#[cfg(not(windows))]
pub fn apply_native_window_icons() {}

#[cfg(windows)]
pub fn create_tray_hicon() -> Option<windows::Win32::UI::WindowsAndMessaging::HICON> {
    let cached = load_cached_icons()?;
    const SIZE: usize = 32;
    if cached.tray_rgba_32.len() < SIZE * SIZE * 4 {
        return None;
    }

    let mut bgra_xor = [0u8; SIZE * SIZE * 4];
    let mut and_mask = [0u8; (SIZE / 8) * SIZE];

    for y in 0..SIZE {
        for x in 0..SIZE {
            let i = (y * SIZE + x) * 4;
            let r = cached.tray_rgba_32[i];
            let g = cached.tray_rgba_32[i + 1];
            let b = cached.tray_rgba_32[i + 2];
            let a = cached.tray_rgba_32[i + 3];
            bgra_xor[i] = b;
            bgra_xor[i + 1] = g;
            bgra_xor[i + 2] = r;
            bgra_xor[i + 3] = a;

            if a < 16 {
                let mask_idx = y * (SIZE / 8) + (x / 8);
                and_mask[mask_idx] |= 1 << (7 - (x % 8));
            }
        }
    }

    unsafe {
        windows::Win32::UI::WindowsAndMessaging::CreateIcon(
            None,
            SIZE as i32,
            SIZE as i32,
            1,
            32,
            and_mask.as_ptr(),
            bgra_xor.as_ptr(),
        )
        .ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_and_downsamples_embedded_logo_cleanly() {
        let cached = load_cached_icons().expect("embedded icon.png should decode cleanly");
        assert_eq!(cached.window_icon.width, 64);
        assert_eq!(cached.window_icon.height, 64);
        assert_eq!(cached.window_icon.rgba.len(), 64 * 64 * 4);
        assert_eq!(cached.tray_rgba_32.len(), 32 * 32 * 4);
    }

    #[test]
    fn alpha_weighted_downsample_prevents_black_edge_halo() {
        // 2x1 source: one opaque bright pink pixel next to one transparent (0,0,0,0) pixel.
        let src = [240u8, 160, 170, 255, 0, 0, 0, 0];
        let out = downsample_rgba(&src, 2, 1, 1, 1);
        assert_eq!(out, vec![240, 160, 170, 128]);
    }

    #[test]
    fn app_logo_texture_caches_per_context_and_survives_context_recreation() {
        for _ in 0..2 {
            let ctx = egui::Context::default();
            let mut out1 = ctx.run_ui(egui::RawInput::default(), |ui| {
                let (rect, _) =
                    ui.allocate_exact_size(egui::Vec2::splat(24.0), egui::Sense::hover());
                assert!(paint_app_logo(ui, rect));
            });
            assert!(
                !out1.textures_delta.set.is_empty(),
                "first frame on a fresh context must upload logo texture once"
            );
            out1.textures_delta.clear();

            let mut out2 = ctx.run_ui(egui::RawInput::default(), |ui| {
                let (rect, _) =
                    ui.allocate_exact_size(egui::Vec2::splat(24.0), egui::Sense::hover());
                assert!(paint_app_logo(ui, rect));
            });
            assert!(
                out2.textures_delta.set.is_empty(),
                "subsequent frames must reuse cached TextureId with zero re-uploads"
            );
            out2.textures_delta.clear();
        }
    }
}
