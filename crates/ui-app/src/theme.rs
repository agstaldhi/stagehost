use eframe::egui::{
    self, Color32, CornerRadius, CursorIcon, Pos2, Rect, ResizeDirection, Response, Sense, Stroke,
    StrokeKind, Vec2,
};

// Stepped anodized dark console surfaces (4 distinct luminance planes).
pub const BG_VOID: Color32 = Color32::from_rgb(11, 13, 17);
pub const BG_WELL: Color32 = BG_VOID;
pub const BG_CHASSIS: Color32 = Color32::from_rgb(19, 22, 28);
pub const BG_PANEL: Color32 = Color32::from_rgb(27, 31, 39);
pub const BG_RACK_HEADER: Color32 = Color32::from_rgb(36, 42, 53);
pub const BG_ROW_EVEN: Color32 = Color32::from_rgb(24, 28, 36);
pub const BG_ROW_ODD: Color32 = Color32::from_rgb(20, 24, 31);

pub const BORDER_CHASSIS: Color32 = Color32::from_rgb(56, 64, 80);
pub const BORDER_HAIRLINE: Color32 = Color32::from_rgb(46, 53, 67);
pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(34, 39, 50);
pub const SPECULAR_TOP: Color32 = Color32::from_rgba_premultiplied(16, 16, 16, 16);

// WCAG AA >= 4.5:1 verified foreground text tokens.
pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(238, 241, 246);
pub const TEXT_SECONDARY: Color32 = Color32::from_rgb(184, 192, 204);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(156, 165, 180);
pub const TEXT_ON_ACCENT: Color32 = Color32::from_rgb(16, 19, 24);

// Primary selection, preset identity, sidechain key, and shortcut accent.
pub const ACCENT_AMBER: Color32 = Color32::from_rgb(240, 160, 48);
pub const ACCENT_AMBER_DIM: Color32 = Color32::from_rgb(61, 43, 18);

// Functional audio telemetry and hazard indicators.
pub const AUDIO_GREEN: Color32 = Color32::from_rgb(58, 208, 126);
pub const AUDIO_YELLOW: Color32 = Color32::from_rgb(240, 180, 41);
pub const AUDIO_RED: Color32 = Color32::from_rgb(244, 110, 110);
pub const AUDIO_RED_ACTIVE: Color32 = Color32::from_rgb(168, 40, 40);
pub const AUDIO_RED_DIM: Color32 = Color32::from_rgb(58, 20, 22);

// StageHost channel strip, signal flow, and TRS patchbay tokens.
pub const SIGNAL_MINT: Color32 = Color32::from_rgb(62, 224, 143);
pub const SIGNAL_MINT_DIM: Color32 = Color32::from_rgb(23, 56, 43);
pub const CABLE_ACTIVE: Color32 = Color32::from_rgb(44, 201, 125);
pub const STRIP_SURFACE: Color32 = Color32::from_rgb(27, 31, 39);
pub const STRIP_SURFACE_ALT: Color32 = Color32::from_rgb(24, 28, 35);
pub const PATCHBAY_WELL: Color32 = Color32::from_rgb(11, 13, 17);
pub const STRIP_FOCUS_BORDER: Color32 = Color32::from_rgb(72, 224, 164);
pub const SLOT_SURFACE: Color32 = Color32::from_rgb(34, 40, 50);
pub const INSPECTOR_SURFACE: Color32 = Color32::from_rgb(23, 27, 34);

pub const STRIP_PRESET_COLORS: &[(&str, Option<[u8; 3]>)] = &[
    ("Default Graphite", None),
    ("Drum Crimson", Some([198, 68, 72])),
    ("Vocal Cyan", Some([56, 176, 204])),
    ("Guitar Cobalt", Some([78, 118, 218])),
    ("Keys Amber", Some([226, 154, 52])),
    ("Synth Emerald", Some([54, 188, 128])),
    ("FX Violet", Some([158, 96, 212])),
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum WindowCaptionAction {
    MinimizeToTray,
    Minimize,
    ToggleMaximize,
    Close,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CableFlavor {
    AudioBus,
    SidechainKey,
}

pub fn configure_studio_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.window_fill = BG_PANEL;
    visuals.panel_fill = BG_CHASSIS;
    visuals.extreme_bg_color = BG_VOID;
    visuals.faint_bg_color = BG_ROW_EVEN;
    visuals.override_text_color = Some(TEXT_PRIMARY);
    visuals.weak_text_color = Some(TEXT_SECONDARY);
    visuals.hyperlink_color = ACCENT_AMBER;

    let control_radius = CornerRadius::same(4);
    visuals.window_corner_radius = CornerRadius::same(8);
    visuals.window_stroke = Stroke::new(1.0, BORDER_CHASSIS);
    visuals.menu_corner_radius = CornerRadius::same(6);
    visuals.popup_shadow = egui::Shadow {
        offset: [0, 6],
        blur: 14,
        spread: 0,
        color: Color32::from_rgba_unmultiplied(0, 0, 0, 120),
    };

    visuals.widgets.noninteractive.bg_fill = BG_PANEL;
    visuals.widgets.noninteractive.weak_bg_fill = BG_PANEL;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER_SUBTLE);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(6);

    visuals.widgets.inactive.bg_fill = Color32::from_rgb(35, 41, 52);
    visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(31, 36, 46);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER_HAIRLINE);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.inactive.corner_radius = control_radius;

    visuals.widgets.hovered.bg_fill = Color32::from_rgb(45, 53, 67);
    visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(42, 49, 62);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, ACCENT_AMBER);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.hovered.corner_radius = control_radius;

    visuals.widgets.active.bg_fill = Color32::from_rgb(64, 48, 24);
    visuals.widgets.active.weak_bg_fill = Color32::from_rgb(58, 44, 22);
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, ACCENT_AMBER);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.active.corner_radius = control_radius;

    visuals.widgets.open.bg_fill = Color32::from_rgb(42, 49, 62);
    visuals.widgets.open.weak_bg_fill = Color32::from_rgb(42, 49, 62);
    visuals.widgets.open.bg_stroke = Stroke::new(1.0, ACCENT_AMBER);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0, TEXT_PRIMARY);
    visuals.widgets.open.corner_radius = control_radius;

    visuals.selection.bg_fill = ACCENT_AMBER_DIM;
    visuals.selection.stroke = Stroke::new(1.0, ACCENT_AMBER);
    ctx.set_visuals(visuals);

    let mut style = (*ctx.global_style()).clone();
    style.animation_time = 0.0;
    style.spacing.item_spacing = Vec2::new(6.0, 5.0);
    style.spacing.button_padding = Vec2::new(9.0, 4.0);
    style.spacing.window_margin = egui::Margin::same(10);
    style.spacing.scroll.bar_width = 6.0;
    style.spacing.scroll.bar_inner_margin = 2.0;
    style.spacing.scroll.bar_outer_margin = 2.0;
    ctx.set_global_style(style);
}

/// Paints a machined studio module surface with a 1px hairline border and top inner specular edge.
pub fn paint_module_card(
    painter: &egui::Painter,
    rect: Rect,
    radius: f32,
    fill: Color32,
    border: Color32,
) {
    painter.rect_filled(rect, radius, fill);
    painter.rect_stroke(rect, radius, Stroke::new(1.0, border), StrokeKind::Inside);
    let inset = radius.max(2.0);
    if rect.width() > inset * 2.0 + 2.0 {
        painter.line_segment(
            [
                egui::pos2(rect.min.x + inset, rect.min.y + 1.0),
                egui::pos2(rect.max.x - inset, rect.min.y + 1.0),
            ],
            Stroke::new(1.0, SPECULAR_TOP),
        );
    }
}

/// Draws a visible keyboard focus outline on custom interactive widgets.
pub fn paint_focus_ring(painter: &egui::Painter, rect: Rect, radius: f32) {
    painter.rect_stroke(
        rect.expand(1.0),
        radius + 1.0,
        Stroke::new(1.5, ACCENT_AMBER),
        StrokeKind::Outside,
    );
}

/// Paints the 1px outer anodized border for borderless windows and handles 8-way native OS resize.
pub fn handle_borderless_resize_and_frame(ctx: &egui::Context, resizable: bool) {
    let screen = ctx.content_rect();
    if !screen.is_positive() {
        return;
    }

    let is_maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
    let fg = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::unique("stagehost_borderless_frame"),
    ));
    if !is_maximized {
        fg.rect_stroke(
            screen,
            0.0,
            Stroke::new(1.0, BORDER_CHASSIS),
            StrokeKind::Inside,
        );
        fg.line_segment(
            [
                egui::pos2(screen.min.x + 1.0, screen.min.y + 1.0),
                egui::pos2(screen.max.x - 1.0, screen.min.y + 1.0),
            ],
            Stroke::new(1.0, SPECULAR_TOP),
        );
    }

    if !resizable || is_maximized {
        return;
    }

    let (hover_pos, primary_pressed) = ctx.input(|i| {
        (
            i.pointer.hover_pos(),
            i.pointer.button_pressed(egui::PointerButton::Primary),
        )
    });
    let Some(pos) = hover_pos else {
        return;
    };

    const GRIP: f32 = 5.0;
    const CORNER: f32 = 10.0;
    let near_l = (pos.x - screen.min.x) <= GRIP;
    let near_r = (screen.max.x - pos.x) <= GRIP;
    let near_t = (pos.y - screen.min.y) <= GRIP;
    let near_b = (screen.max.y - pos.y) <= GRIP;
    if !(near_l || near_r || near_t || near_b) {
        return;
    }

    let corner_l = (pos.x - screen.min.x) <= CORNER;
    let corner_r = (screen.max.x - pos.x) <= CORNER;
    let corner_t = (pos.y - screen.min.y) <= CORNER;
    let corner_b = (screen.max.y - pos.y) <= CORNER;

    let dir = match (
        near_l || ( (near_t || near_b) && corner_l ),
        near_r || ( (near_t || near_b) && corner_r ),
        near_t || ( (near_l || near_r) && corner_t ),
        near_b || ( (near_l || near_r) && corner_b ),
    ) {
        (true, false, true, false) => Some((ResizeDirection::NorthWest, CursorIcon::ResizeNwSe)),
        (false, true, true, false) => Some((ResizeDirection::NorthEast, CursorIcon::ResizeNeSw)),
        (true, false, false, true) => Some((ResizeDirection::SouthWest, CursorIcon::ResizeNeSw)),
        (false, true, false, true) => Some((ResizeDirection::SouthEast, CursorIcon::ResizeNwSe)),
        (true, false, false, false) => Some((ResizeDirection::West, CursorIcon::ResizeHorizontal)),
        (false, true, false, false) => Some((ResizeDirection::East, CursorIcon::ResizeHorizontal)),
        (false, false, true, false) => Some((ResizeDirection::North, CursorIcon::ResizeVertical)),
        (false, false, false, true) => Some((ResizeDirection::South, CursorIcon::ResizeVertical)),
        _ => None,
    };

    if let Some((resize_dir, cursor)) = dir {
        ctx.set_cursor_icon(cursor);
        if primary_pressed {
            ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(resize_dir));
        }
    }
}

/// Draws StageHost's custom vector patch-wave hardware emblem.
pub fn draw_stagehost_emblem(painter: &egui::Painter, rect: Rect, engine_running: bool) {
    let accent = if engine_running {
        SIGNAL_MINT
    } else {
        ACCENT_AMBER
    };
    let bg = if engine_running {
        SIGNAL_MINT_DIM
    } else {
        ACCENT_AMBER_DIM
    };
    painter.rect_filled(rect, 4.0, bg);
    painter.rect_stroke(rect, 4.0, Stroke::new(1.0, accent), StrokeKind::Inside);

    let c = rect.center();
    let w = rect.width() * 0.30;
    let h = rect.height() * 0.24;
    let p0 = egui::pos2(c.x - w, c.y + h * 0.6);
    let p1 = egui::pos2(c.x - w * 0.35, c.y - h);
    let p2 = egui::pos2(c.x + w * 0.35, c.y + h);
    let p3 = egui::pos2(c.x + w, c.y - h * 0.6);
    painter.line_segment([p0, p1], Stroke::new(1.6, accent));
    painter.line_segment([p1, p2], Stroke::new(1.6, accent));
    painter.line_segment([p2, p3], Stroke::new(1.6, accent));
    painter.circle_filled(p0, 1.6, TEXT_PRIMARY);
    painter.circle_filled(p3, 1.6, TEXT_PRIMARY);
}

/// Draws precision vector window caption controls (Tray, Minimize, Maximize/Restore, Close).
pub fn draw_window_caption_buttons(
    ui: &mut egui::Ui,
    show_tray: bool,
    show_min_max: bool,
    is_maximized: bool,
) -> Option<WindowCaptionAction> {
    let mut action = None;
    ui.spacing_mut().item_spacing.x = 3.0;

    if draw_single_caption_button(ui, CaptionGlyph::Close, "Close window") {
        action = Some(WindowCaptionAction::Close);
    }
    if show_min_max {
        let max_tip = if is_maximized {
            "Restore window size"
        } else {
            "Maximize window"
        };
        let glyph = if is_maximized {
            CaptionGlyph::Restore
        } else {
            CaptionGlyph::Maximize
        };
        if draw_single_caption_button(ui, glyph, max_tip) {
            action = Some(WindowCaptionAction::ToggleMaximize);
        }
        if draw_single_caption_button(ui, CaptionGlyph::Minimize, "Minimize to taskbar") {
            action = Some(WindowCaptionAction::Minimize);
        }
    }
    if show_tray
        && draw_single_caption_button(
            ui,
            CaptionGlyph::Tray,
            "Dock to System Tray (releases UI & OpenGL memory while audio runs)",
        )
    {
        action = Some(WindowCaptionAction::MinimizeToTray);
    }

    action
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CaptionGlyph {
    Tray,
    Minimize,
    Maximize,
    Restore,
    Close,
}

fn draw_single_caption_button(ui: &mut egui::Ui, glyph: CaptionGlyph, tooltip: &str) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(28.0, 22.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let kb_activate = resp.has_focus()
        && ui.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Space));

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let is_close = glyph == CaptionGlyph::Close;
        let hovered = resp.hovered() || resp.is_pointer_button_down_on();
        if hovered {
            let fill = if is_close {
                AUDIO_RED_ACTIVE
            } else if glyph == CaptionGlyph::Tray {
                ACCENT_AMBER_DIM
            } else {
                BG_RACK_HEADER
            };
            let stroke = if is_close {
                AUDIO_RED
            } else if glyph == CaptionGlyph::Tray {
                ACCENT_AMBER
            } else {
                BORDER_HAIRLINE
            };
            painter.rect_filled(rect, 4.0, fill);
            painter.rect_stroke(rect, 4.0, Stroke::new(1.0, stroke), StrokeKind::Inside);
        }
        if resp.has_focus() {
            paint_focus_ring(painter, rect, 4.0);
        }

        let fg = if hovered {
            if glyph == CaptionGlyph::Tray {
                ACCENT_AMBER
            } else {
                TEXT_PRIMARY
            }
        } else {
            TEXT_SECONDARY
        };
        let c = rect.center();
        let s = Stroke::new(1.35, fg);
        match glyph {
            CaptionGlyph::Minimize => {
                painter.line_segment([egui::pos2(c.x - 4.5, c.y + 2.5), egui::pos2(c.x + 4.5, c.y + 2.5)], s);
            }
            CaptionGlyph::Maximize => {
                let box_r = Rect::from_center_size(c, Vec2::splat(8.5));
                painter.rect_stroke(box_r, 1.0, s, StrokeKind::Inside);
            }
            CaptionGlyph::Restore => {
                let back_r = Rect::from_center_size(egui::pos2(c.x + 1.2, c.y - 1.2), Vec2::splat(7.0));
                let front_r = Rect::from_center_size(egui::pos2(c.x - 1.2, c.y + 1.2), Vec2::splat(7.0));
                painter.rect_stroke(back_r, 1.0, s, StrokeKind::Inside);
                painter.rect_filled(front_r, 1.0, BG_PANEL);
                painter.rect_stroke(front_r, 1.0, s, StrokeKind::Inside);
            }
            CaptionGlyph::Close => {
                painter.line_segment([egui::pos2(c.x - 4.0, c.y - 4.0), egui::pos2(c.x + 4.0, c.y + 4.0)], s);
                painter.line_segment([egui::pos2(c.x + 4.0, c.y - 4.0), egui::pos2(c.x - 4.0, c.y + 4.0)], s);
            }
            CaptionGlyph::Tray => {
                // Vector tray tray-well + downward dock arrow.
                painter.line_segment([egui::pos2(c.x - 4.5, c.y + 4.0), egui::pos2(c.x + 4.5, c.y + 4.0)], s);
                painter.line_segment([egui::pos2(c.x - 4.5, c.y + 1.5), egui::pos2(c.x - 4.5, c.y + 4.0)], s);
                painter.line_segment([egui::pos2(c.x + 4.5, c.y + 1.5), egui::pos2(c.x + 4.5, c.y + 4.0)], s);
                painter.line_segment([egui::pos2(c.x, c.y - 4.5), egui::pos2(c.x, c.y + 1.8)], s);
                painter.line_segment([egui::pos2(c.x - 2.6, c.y - 0.6), egui::pos2(c.x, c.y + 2.0)], s);
                painter.line_segment([egui::pos2(c.x + 2.6, c.y - 0.6), egui::pos2(c.x, c.y + 2.0)], s);
            }
        }
    }

    resp.on_hover_text(tooltip).clicked() || kb_activate
}

/// Reliable borderless titlebar drag & double-click maximize handler for `winit 0.30` on Windows.
/// Sends `ViewportCommand::StartDrag` at most once per primary press only after pointer movement begins,
/// preventing `winit`'s internal `dragging` flag from latching on stationary clicks or double-clicks.
pub fn handle_titlebar_drag(
    ctx: &egui::Context,
    drag_id: egui::Id,
    pointer_in_drag_zone: bool,
    allow_maximize: bool,
    is_maximized: bool,
) {
    let (primary_pressed, primary_down, double_clicked, delta_sq) = ctx.input(|i| {
        (
            i.pointer.button_pressed(egui::PointerButton::Primary),
            i.pointer.primary_down(),
            i.pointer.button_double_clicked(egui::PointerButton::Primary),
            i.pointer.delta().length_sq(),
        )
    });

    #[derive(Clone, Copy, Default)]
    struct TitlebarDragLatch {
        armed: bool,
        dispatched: bool,
    }

    if !primary_down {
        ctx.data_mut(|d| d.remove::<TitlebarDragLatch>(drag_id));
        return;
    }

    if allow_maximize && pointer_in_drag_zone && double_clicked {
        ctx.data_mut(|d| d.remove::<TitlebarDragLatch>(drag_id));
        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_maximized));
        return;
    }

    let mut latch = ctx
        .data_mut(|d| d.get_temp::<TitlebarDragLatch>(drag_id))
        .unwrap_or_default();

    if primary_pressed && pointer_in_drag_zone {
        latch.armed = true;
        latch.dispatched = false;
    }

    if latch.armed && !latch.dispatched && delta_sq > 0.25 {
        latch.dispatched = true;
        ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }

    ctx.data_mut(|d| d.insert_temp(drag_id, latch));
}

/// Renders a unified borderless draggable titlebar for secondary modal viewports.
/// Returns `true` when the user clicks the Close button.
pub fn draw_modal_titlebar(
    ui: &mut egui::Ui,
    title: &str,
    subtitle: Option<&str>,
    resizable: bool,
) -> bool {
    let mut close_clicked = false;
    let is_maximized = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
    let bar_h = 32.0;
    let full_w = ui.available_width().max(180.0);
    let (bar_rect, _drag_resp) =
        ui.allocate_exact_size(Vec2::new(full_w, bar_h), Sense::click_and_drag());

    let buttons_w = if resizable { 64.0 } else { 34.0 };
    let drag_zone = Rect::from_min_max(
        egui::pos2(bar_rect.min.x, bar_rect.min.y + 3.0),
        egui::pos2(
            (bar_rect.max.x - buttons_w).max(bar_rect.min.x + 40.0),
            bar_rect.max.y,
        ),
    );
    let pointer_in_drag = ui
        .ctx()
        .pointer_latest_pos()
        .is_some_and(|p| drag_zone.contains(p));
    handle_titlebar_drag(
        ui.ctx(),
        ui.make_persistent_id(("modal_titlebar_drag", title)),
        pointer_in_drag,
        resizable,
        is_maximized,
    );

    let emblem_rect = Rect::from_center_size(
        egui::pos2(bar_rect.min.x + 11.0, bar_rect.center().y),
        Vec2::splat(20.0),
    );
    if !crate::icon::paint_app_logo(ui, emblem_rect) {
        draw_stagehost_emblem(ui.painter(), emblem_rect, true);
    }

    let title_x = emblem_rect.max.x + 8.0;
    let title_galley = ui.painter().layout_no_wrap(
        title.to_string(),
        egui::FontId::proportional(13.0),
        TEXT_PRIMARY,
    );
    let title_pos = egui::pos2(title_x, bar_rect.center().y - title_galley.size().y * 0.5);
    let sub_x = title_pos.x + title_galley.size().x + 10.0;
    ui.painter().galley(title_pos, title_galley, TEXT_PRIMARY);

    if let Some(sub) = subtitle {
        if sub_x + 40.0 < drag_zone.max.x {
            let clip = Rect::from_min_max(
                egui::pos2(sub_x, bar_rect.min.y),
                egui::pos2(drag_zone.max.x - 4.0, bar_rect.max.y),
            );
            ui.painter().with_clip_rect(clip).text(
                egui::pos2(sub_x, bar_rect.center().y),
                egui::Align2::LEFT_CENTER,
                sub,
                egui::FontId::monospace(10.5),
                TEXT_MUTED,
            );
        }
    }

    let mut right_ui = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(bar_rect)
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
    );
    if let Some(act) = draw_window_caption_buttons(&mut right_ui, false, false, is_maximized) {
        if act == WindowCaptionAction::Close {
            close_clicked = true;
        }
    }
    if resizable {
        let glyph = if is_maximized {
            CaptionGlyph::Restore
        } else {
            CaptionGlyph::Maximize
        };
        let tip = if is_maximized {
            "Restore modal size"
        } else {
            "Maximize modal"
        };
        if draw_single_caption_button(&mut right_ui, glyph, tip) {
            ui.ctx()
                .send_viewport_cmd(egui::ViewportCommand::Maximized(!is_maximized));
        }
    }

    close_clicked
}

#[derive(Clone, Copy, Default)]
struct MeterHoldState {
    hold_l: f32,
    hold_r: f32,
    clipped: bool,
}

fn update_meter_hold(
    ui: &egui::Ui,
    id: egui::Id,
    peak_l: f32,
    peak_r: f32,
    clear: bool,
) -> MeterHoldState {
    let dt = ui.input(|i| i.stable_dt.clamp(0.0, 0.1));
    let decay = 0.72_f32.powf(dt * 6.0);
    ui.ctx().data_mut(|d| {
        let mut st = d.get_temp::<MeterHoldState>(id).unwrap_or_default();
        if clear {
            st = MeterHoldState {
                hold_l: peak_l,
                hold_r: peak_r,
                clipped: peak_l >= 0.99 || peak_r >= 0.99,
            };
        } else {
            st.hold_l = (st.hold_l * decay).max(peak_l);
            st.hold_r = (st.hold_r * decay).max(peak_r);
            if peak_l >= 0.99 || peak_r >= 0.99 {
                st.clipped = true;
            }
        }
        d.insert_temp(id, st);
        st
    })
}

/// Draws a recessed jewel LED indicator marking a real engine or rack power state.
pub fn draw_led_indicator(ui: &mut egui::Ui, active: bool, active_color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(11.0), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let painter = ui.painter();
    let c = rect.center();
    if active {
        let halo = Color32::from_rgba_unmultiplied(
            active_color.r(),
            active_color.g(),
            active_color.b(),
            48,
        );
        painter.circle_filled(c, 5.2, halo);
        painter.circle_filled(c, 3.6, active_color);
        painter.circle_filled(
            egui::pos2(c.x - 1.0, c.y - 1.0),
            1.1,
            Color32::from_rgba_unmultiplied(255, 255, 255, 140),
        );
    } else {
        painter.circle_filled(c, 3.8, Color32::from_rgb(38, 43, 52));
    }
    painter.circle_stroke(c, 3.9, Stroke::new(1.0, BG_VOID));
}

/// Tactile console push-button switch with integrated micro-LED pip, pointer cursor, and focus state.
pub fn draw_hardware_toggle(
    ui: &mut egui::Ui,
    active: &mut bool,
    label: &str,
    active_bg: Color32,
    active_fg: Color32,
    min_width: f32,
) -> Response {
    let btn = if *active {
        egui::Button::new(egui::RichText::new(label).small().strong().color(active_fg))
            .fill(active_bg)
            .stroke(Stroke::new(1.0, active_bg))
            .corner_radius(CornerRadius::same(4))
            .min_size(Vec2::new(min_width, 22.0))
    } else {
        egui::Button::new(egui::RichText::new(label).small().color(TEXT_SECONDARY))
            .fill(Color32::from_rgb(32, 37, 47))
            .stroke(Stroke::new(1.0, BORDER_HAIRLINE))
            .corner_radius(CornerRadius::same(4))
            .min_size(Vec2::new(min_width, 22.0))
    };
    let resp = ui.add(btn);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if resp.clicked() {
        *active = !*active;
    }
    resp
}

/// Compact horizontal stereo dBFS LED meter with 3-band zones, peak hold, and click/keyboard clear.
pub fn draw_stereo_meter(ui: &mut egui::Ui, peak_l: f32, peak_r: f32, width: f32) {
    let desired = Vec2::new(width, 16.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if !ui.is_rect_visible(rect) {
        return;
    }

    let kb_clear = resp.has_focus()
        && ui.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Space));
    let hold = update_meter_hold(ui, resp.id, peak_l, peak_r, resp.clicked() || kb_clear);
    let painter = ui.painter();
    painter.rect_filled(rect, 2.0, BG_VOID);
    let border_color = if hold.clipped { AUDIO_RED } else { BORDER_HAIRLINE };
    painter.rect_stroke(rect, 2.0, Stroke::new(1.0, border_color), StrokeKind::Inside);
    if resp.has_focus() {
        paint_focus_ring(painter, rect, 2.0);
    }

    let inner = rect.shrink(2.0);
    let bar_h = ((inner.height() - 2.0) * 0.5).max(3.0);
    let top_rect = Rect::from_min_size(inner.min, Vec2::new(inner.width(), bar_h));
    let bot_rect = Rect::from_min_size(
        egui::pos2(inner.min.x, inner.min.y + bar_h + 2.0),
        Vec2::new(inner.width(), bar_h),
    );

    paint_segmented_horizontal_bar(painter, top_rect, peak_l, hold.hold_l);
    paint_segmented_horizontal_bar(painter, bot_rect, peak_r, hold.hold_r);

    resp.on_hover_ui(|ui| {
        ui.label(format!(
            "L: {:.1} dBFS (Peak {:.1}) | R: {:.1} dBFS (Peak {:.1})\nClick meter to clear clip/peak hold",
            audio_core::linear_to_db(peak_l),
            audio_core::linear_to_db(hold.hold_l),
            audio_core::linear_to_db(peak_r),
            audio_core::linear_to_db(hold.hold_r),
        ));
    });
}

fn paint_segmented_horizontal_bar(
    painter: &egui::Painter,
    rect: Rect,
    linear_peak: f32,
    hold_peak: f32,
) {
    let db = audio_core::linear_to_db(linear_peak);
    let norm = ((db + 60.0) / 60.0).clamp(0.0, 1.0);
    if norm > 0.001 {
        let hot_t = (-9.0 + 60.0) / 60.0;
        let clip_t = (-1.0 + 60.0) / 60.0;

        let g_end = norm.min(hot_t);
        if g_end > 0.0 {
            painter.rect_filled(
                Rect::from_min_size(rect.min, Vec2::new(rect.width() * g_end, rect.height())),
                0.5,
                AUDIO_GREEN,
            );
        }
        if norm > hot_t {
            let y_end = norm.min(clip_t);
            painter.rect_filled(
                Rect::from_min_max(
                    egui::pos2(rect.min.x + rect.width() * hot_t, rect.min.y),
                    egui::pos2(rect.min.x + rect.width() * y_end, rect.max.y),
                ),
                0.0,
                AUDIO_YELLOW,
            );
        }
        if norm > clip_t {
            painter.rect_filled(
                Rect::from_min_max(
                    egui::pos2(rect.min.x + rect.width() * clip_t, rect.min.y),
                    egui::pos2(rect.min.x + rect.width() * norm, rect.max.y),
                ),
                0.0,
                AUDIO_RED,
            );
        }
    }

    let hold_db = audio_core::linear_to_db(hold_peak);
    let hold_norm = ((hold_db + 60.0) / 60.0).clamp(0.0, 1.0);
    if hold_norm > 0.01 {
        let x = (rect.min.x + rect.width() * hold_norm - 1.5).max(rect.min.x);
        let tick = Rect::from_min_size(egui::pos2(x, rect.min.y), Vec2::new(1.8, rect.height()));
        let tick_color = if hold_db >= -1.0 { AUDIO_RED } else { TEXT_PRIMARY };
        painter.rect_filled(tick, 0.0, tick_color);
    }
}

/// Vertical stereo LED bargraph meter with top clip latch jewel and dBFS calibration ticks.
pub fn draw_vertical_stereo_meter(
    ui: &mut egui::Ui,
    peak_l: f32,
    peak_r: f32,
    width: f32,
    height: f32,
) {
    let desired = Vec2::new(width, height);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if !ui.is_rect_visible(rect) {
        return;
    }

    let kb_clear = resp.has_focus()
        && ui.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Space));
    let hold = update_meter_hold(ui, resp.id, peak_l, peak_r, resp.clicked() || kb_clear);
    let painter = ui.painter();
    painter.rect_filled(rect, 2.0, BG_VOID);
    let border_color = if hold.clipped { AUDIO_RED } else { BORDER_SUBTLE };
    painter.rect_stroke(rect, 2.0, Stroke::new(1.0, border_color), StrokeKind::Inside);
    if resp.has_focus() {
        paint_focus_ring(painter, rect, 2.0);
    }

    // Top 3px clip latch jewel bar.
    let clip_rect = Rect::from_min_max(
        egui::pos2(rect.min.x + 2.0, rect.min.y + 2.0),
        egui::pos2(rect.max.x - 2.0, rect.min.y + 5.0),
    );
    painter.rect_filled(
        clip_rect,
        1.0,
        if hold.clipped {
            AUDIO_RED
        } else {
            Color32::from_rgb(30, 22, 24)
        },
    );

    let inner = Rect::from_min_max(
        egui::pos2(rect.min.x + 2.5, rect.min.y + 7.0),
        egui::pos2(rect.max.x - 2.5, rect.max.y - 2.5),
    );
    let gap = 2.5;
    let bar_w = ((inner.width() - gap) * 0.5).max(3.5);
    let left_rect = Rect::from_min_size(inner.min, Vec2::new(bar_w, inner.height()));
    let right_rect = Rect::from_min_size(
        egui::pos2(inner.min.x + bar_w + gap, inner.min.y),
        Vec2::new(bar_w, inner.height()),
    );

    paint_segmented_vertical_bar(painter, left_rect, peak_l, hold.hold_l);
    paint_segmented_vertical_bar(painter, right_rect, peak_r, hold.hold_r);

    resp.on_hover_ui(|ui| {
        ui.label(format!(
            "L: {:.1} dBFS (Peak {:.1}) | R: {:.1} dBFS (Peak {:.1})\nClick meter to clear clip/peak hold",
            audio_core::linear_to_db(peak_l),
            audio_core::linear_to_db(hold.hold_l),
            audio_core::linear_to_db(peak_r),
            audio_core::linear_to_db(hold.hold_r),
        ));
    });
}

/// Paints a 3-band vertical LED bargraph column (green -> amber -> coral) in O(1) draw primitives.
pub fn paint_segmented_vertical_bar(
    painter: &egui::Painter,
    rect: Rect,
    linear_peak: f32,
    hold_peak: f32,
) {
    // Faint unlit LED rail backdrop.
    painter.rect_filled(rect, 1.0, Color32::from_rgb(17, 21, 27));

    let db = audio_core::linear_to_db(linear_peak);
    let norm = ((db + 60.0) / 60.0).clamp(0.0, 1.0);
    if norm > 0.002 {
        let hot_t = (-9.0 + 60.0) / 60.0;
        let clip_t = (-1.0 + 60.0) / 60.0;

        let g_end = norm.min(hot_t);
        if g_end > 0.0 {
            let h = rect.height() * g_end;
            painter.rect_filled(
                Rect::from_min_max(
                    egui::pos2(rect.min.x, rect.max.y - h),
                    rect.max,
                ),
                0.5,
                SIGNAL_MINT,
            );
        }
        if norm > hot_t {
            let y_end = norm.min(clip_t);
            painter.rect_filled(
                Rect::from_min_max(
                    egui::pos2(rect.min.x, rect.max.y - rect.height() * y_end),
                    egui::pos2(rect.max.x, rect.max.y - rect.height() * hot_t),
                ),
                0.0,
                AUDIO_YELLOW,
            );
        }
        if norm > clip_t {
            painter.rect_filled(
                Rect::from_min_max(
                    egui::pos2(rect.min.x, rect.max.y - rect.height() * norm),
                    egui::pos2(rect.max.x, rect.max.y - rect.height() * clip_t),
                ),
                0.0,
                AUDIO_RED,
            );
        }

        // Fixed O(1) horizontal LED notch dividers over the active signal column.
        const NOTCHES: usize = 16;
        let step_h = rect.height() / NOTCHES as f32;
        if step_h >= 4.0 {
            let active_top = rect.max.y - rect.height() * norm;
            for idx in 1..NOTCHES {
                let y = rect.max.y - (idx as f32) * step_h;
                if y < active_top {
                    break;
                }
                painter.line_segment(
                    [egui::pos2(rect.min.x, y), egui::pos2(rect.max.x, y)],
                    Stroke::new(1.0, BG_VOID),
                );
            }
        }
    }

    let hold_db = audio_core::linear_to_db(hold_peak);
    let hold_norm = ((hold_db + 60.0) / 60.0).clamp(0.0, 1.0);
    if hold_norm > 0.01 {
        let y = (rect.max.y - rect.height() * hold_norm).clamp(rect.min.y, rect.max.y - 2.0);
        let tick = Rect::from_min_size(egui::pos2(rect.min.x, y), Vec2::new(rect.width(), 1.8));
        let tick_color = if hold_db >= -1.0 { AUDIO_RED } else { TEXT_PRIMARY };
        painter.rect_filled(tick, 0.0, tick_color);
    }
}

/// Real-time chromatic tuner deviation strobe/needle bar (-50 cents to +50 cents).
pub fn draw_tuner_deviation_bar(ui: &mut egui::Ui, cents: f32, active: bool) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(82.0, 15.0), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let painter = ui.painter();
    painter.rect_filled(rect, 3.0, BG_VOID);
    painter.rect_stroke(rect, 3.0, Stroke::new(1.0, BORDER_HAIRLINE), StrokeKind::Inside);

    let center_x = rect.center().x;
    for frac in [-0.5_f32, 0.0, 0.5] {
        let tx = center_x + frac * (rect.width() - 10.0);
        let col = if frac == 0.0 {
            SIGNAL_MINT_DIM
        } else {
            BORDER_SUBTLE
        };
        painter.line_segment(
            [
                egui::pos2(tx, rect.min.y + 2.0),
                egui::pos2(tx, rect.max.y - 2.0),
            ],
            Stroke::new(1.0, col),
        );
    }

    if active {
        let norm = (cents / 50.0).clamp(-1.0, 1.0);
        let x = center_x + norm * (rect.width() * 0.5 - 5.0);
        let in_tune = cents.abs() <= 5.0;
        let needle_color = if in_tune { SIGNAL_MINT } else { ACCENT_AMBER };
        let needle = Rect::from_center_size(
            egui::pos2(x, rect.center().y),
            Vec2::new(if in_tune { 5.0 } else { 3.5 }, rect.height() - 4.0),
        );
        painter.rect_filled(needle, 1.5, needle_color);
    }
}

/// Blends an optional RGB strip tint safely into a dark studio base color, clamping mix so WCAG AA >= 4.6:1 holds.
pub fn blend_strip_tint(base: Color32, tint: Option<[u8; 3]>, amount: f32) -> Color32 {
    let Some([tr, tg, tb]) = tint else {
        return base;
    };
    let safe_amount = amount.clamp(0.0, 0.11);
    let mix = |b: u8, t: u8| -> u8 {
        ((b as f32) * (1.0 - safe_amount) + (t as f32) * safe_amount).round() as u8
    };
    Color32::from_rgb(mix(base.r(), tr), mix(base.g(), tg), mix(base.b(), tb))
}

/// Draws a precision rotary encoder knob with anodized cap, value arc, pointer cursor, focus ring, and keyboard stepping.
#[allow(clippy::too_many_arguments)]
pub fn draw_rotary_knob(
    ui: &mut egui::Ui,
    id: egui::Id,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    default_value: f32,
    diameter: f32,
    arc_color: Color32,
    bipolar: bool,
) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(Vec2::splat(diameter), Sense::click_and_drag());
    let span = (*range.end() - *range.start()).max(1e-5);

    if resp.hovered() || resp.dragged() {
        ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
    }
    if resp.dragged() {
        let delta_y = -resp.drag_delta().y;
        let fine = if ui.input(|i| i.modifiers.shift) {
            0.25
        } else {
            1.0
        };
        *value = (*value + (delta_y / 110.0) * span * fine).clamp(*range.start(), *range.end());
        resp.mark_changed();
    }
    if resp.double_clicked() {
        *value = default_value.clamp(*range.start(), *range.end());
        resp.mark_changed();
    }
    if resp.has_focus() {
        let step = span * if ui.input(|i| i.modifiers.shift) { 0.01 } else { 0.04 };
        let kb_delta = ui.input(|i| {
            if i.key_pressed(egui::Key::ArrowUp) || i.key_pressed(egui::Key::ArrowRight) {
                step
            } else if i.key_pressed(egui::Key::ArrowDown) || i.key_pressed(egui::Key::ArrowLeft) {
                -step
            } else {
                0.0
            }
        });
        if kb_delta.abs() > 0.0 {
            *value = (*value + kb_delta).clamp(*range.start(), *range.end());
            resp.mark_changed();
        }
    }

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if resp.has_focus() {
            paint_focus_ring(painter, rect, diameter * 0.5);
        }

        let center = rect.center();
        let radius = diameter * 0.5 - 1.8;
        let start_angle = 135.0_f32.to_radians();
        let sweep_total = 270.0_f32.to_radians();
        let norm = ((*value - *range.start()) / span).clamp(0.0, 1.0);
        let angle = start_angle + norm * sweep_total;

        // Recessed outer arc groove.
        paint_arc(
            painter,
            center,
            radius,
            start_angle,
            start_angle + sweep_total,
            Stroke::new(2.2, BG_VOID),
        );

        let (arc_from, arc_to) = if bipolar {
            let mid_angle = start_angle + 0.5 * sweep_total;
            if angle >= mid_angle {
                (mid_angle, angle)
            } else {
                (angle, mid_angle)
            }
        } else {
            (start_angle, angle)
        };
        if (arc_to - arc_from).abs() > 0.01 {
            paint_arc(
                painter,
                center,
                radius,
                arc_from,
                arc_to,
                Stroke::new(2.3, arc_color),
            );
        }

        // Machined anodized knob cap + inner bevel ring + crisp pointer needle.
        let cap_r = (radius - 2.4).max(3.5);
        let cap_fill = if resp.hovered() || resp.dragged() {
            Color32::from_rgb(52, 60, 74)
        } else {
            Color32::from_rgb(36, 42, 52)
        };
        painter.circle_filled(egui::pos2(center.x, center.y + 1.0), cap_r, BG_VOID);
        painter.circle_filled(center, cap_r, cap_fill);
        painter.circle_stroke(center, cap_r, Stroke::new(1.0, Color32::from_rgb(16, 19, 24)));
        if cap_r >= 5.5 {
            painter.circle_stroke(center, cap_r - 1.0, Stroke::new(0.8, SPECULAR_TOP));
        }

        let dir = Vec2::new(angle.cos(), angle.sin());
        painter.line_segment(
            [center + dir * (cap_r * 0.22), center + dir * (cap_r - 1.2)],
            Stroke::new(1.6, TEXT_PRIMARY),
        );
    }

    let _ = id;
    resp
}

fn paint_arc(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    from_angle: f32,
    to_angle: f32,
    stroke: Stroke,
) {
    const STEPS: usize = 16;
    let mut prev = center + Vec2::new(from_angle.cos(), from_angle.sin()) * radius;
    for i in 1..=STEPS {
        let t = i as f32 / STEPS as f32;
        let a = from_angle + (to_angle - from_angle) * t;
        let next = center + Vec2::new(a.cos(), a.sin()) * radius;
        painter.line_segment([prev, next], stroke);
        prev = next;
    }
}

/// Sculpted vertical studio console fader with calibrated ticks, concave 3D saddle cap, focus ring, and keyboard stepping.
#[allow(clippy::too_many_arguments)]
pub fn draw_vertical_fader(
    ui: &mut egui::Ui,
    value_db: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    default_db: f32,
    width: f32,
    height: f32,
    selected: bool,
    meter_peaks: Option<(f32, f32)>,
) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click_and_drag());
    let min_db = *range.start();
    let max_db = *range.end();
    let span = (max_db - min_db).max(1e-4);
    let pad_y = 14.0;
    let travel_top = rect.min.y + pad_y;
    let travel_bot = rect.max.y - pad_y;
    let travel_h = (travel_bot - travel_top).max(16.0);

    if resp.dragged() {
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        let dy = -resp.drag_delta().y;
        let fine = if ui.input(|i| i.modifiers.shift) {
            0.25
        } else {
            1.0
        };
        *value_db = (*value_db + (dy / travel_h) * span * fine).clamp(min_db, max_db);
        resp.mark_changed();
    } else {
        if resp.hovered() {
            ui.ctx().set_cursor_icon(CursorIcon::Grab);
        }
        if resp.clicked() {
            if let Some(pos) = resp.interact_pointer_pos() {
                let norm = ((travel_bot - pos.y) / travel_h).clamp(0.0, 1.0);
                *value_db = min_db + norm * span;
                resp.mark_changed();
            }
        }
    }
    if resp.double_clicked() {
        *value_db = default_db.clamp(min_db, max_db);
        resp.mark_changed();
    }
    if resp.has_focus() {
        let step = if ui.input(|i| i.modifiers.shift) { 0.2 } else { 1.0 };
        let kb_delta = ui.input(|i| {
            if i.key_pressed(egui::Key::ArrowUp) {
                step
            } else if i.key_pressed(egui::Key::ArrowDown) {
                -step
            } else if i.key_pressed(egui::Key::Home) {
                default_db - *value_db
            } else {
                0.0
            }
        });
        if kb_delta.abs() > 0.0 {
            *value_db = (*value_db + kb_delta).clamp(min_db, max_db);
            resp.mark_changed();
        }
    }

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if resp.has_focus() {
            paint_focus_ring(painter, rect, 4.0);
        }
        let center_x = rect.center().x;

        if let Some((peak_l, peak_r)) = meter_peaks {
            let meter_rect = Rect::from_min_max(
                egui::pos2(center_x + 8.0, travel_top),
                egui::pos2(rect.max.x - 3.0, travel_bot),
            );
            if meter_rect.width() >= 4.0 {
                painter.rect_filled(meter_rect, 1.5, BG_VOID);
                let hold = update_meter_hold(ui, resp.id.with("fader_meter"), peak_l, peak_r, false);
                let half_w = ((meter_rect.width() - 1.0) * 0.5).max(1.5);
                let l_rect = Rect::from_min_size(meter_rect.min, Vec2::new(half_w, meter_rect.height()));
                let r_rect = Rect::from_min_size(
                    egui::pos2(meter_rect.min.x + half_w + 1.0, meter_rect.min.y),
                    Vec2::new(half_w, meter_rect.height()),
                );
                paint_segmented_vertical_bar(painter, l_rect, peak_l, hold.hold_l);
                paint_segmented_vertical_bar(painter, r_rect, peak_r, hold.hold_r);
            }
        }

        let slot_x = if meter_peaks.is_some() {
            center_x - 5.0
        } else {
            center_x
        };

        // Precision lateral calibration ticks along the fader throw.
        for db_tick in [12.0_f32, 6.0, 0.0, -6.0, -12.0, -24.0, -36.0, -48.0] {
            if !(min_db..=max_db).contains(&db_tick) {
                continue;
            }
            let tick_norm = (db_tick - min_db) / span;
            let ty = travel_bot - tick_norm * travel_h;
            let is_unity = db_tick.abs() < 0.01;
            let reach = if is_unity { 12.5 } else { 8.5 };
            let col = if is_unity {
                if selected { SIGNAL_MINT } else { TEXT_SECONDARY }
            } else {
                Color32::from_rgb(54, 62, 76)
            };
            painter.line_segment(
                [egui::pos2(slot_x - reach, ty), egui::pos2(slot_x - 3.8, ty)],
                Stroke::new(if is_unity { 1.4 } else { 1.0 }, col),
            );
            painter.line_segment(
                [egui::pos2(slot_x + 3.8, ty), egui::pos2(slot_x + reach, ty)],
                Stroke::new(if is_unity { 1.4 } else { 1.0 }, col),
            );
        }

        // Recessed vertical fader slot well.
        let slot_rect = Rect::from_center_size(
            egui::pos2(slot_x, rect.center().y),
            Vec2::new(5.0, travel_h + 6.0),
        );
        painter.rect_filled(slot_rect, 2.0, BG_VOID);
        painter.rect_stroke(
            slot_rect,
            2.0,
            Stroke::new(1.0, BORDER_SUBTLE),
            StrokeKind::Inside,
        );

        let val_norm = ((*value_db - min_db) / span).clamp(0.0, 1.0);
        let thumb_y = travel_bot - val_norm * travel_h;
        let active_stem_col = if selected {
            SIGNAL_MINT
        } else {
            Color32::from_rgb(64, 78, 96)
        };
        if travel_bot > thumb_y + 1.0 {
            let active_track = Rect::from_min_max(
                egui::pos2(slot_x - 1.2, thumb_y),
                egui::pos2(slot_x + 1.2, travel_bot),
            );
            painter.rect_filled(active_track, 1.0, active_stem_col);
        }

        // Sculpted 3D concave studio fader cap (pure vector, zero textures).
        let cap_w = 21.0;
        let cap_h = 24.0;
        let cap_rect = Rect::from_center_size(egui::pos2(slot_x, thumb_y), Vec2::new(cap_w, cap_h));
        let shadow_rect = cap_rect.translate(Vec2::new(0.0, 2.0));
        painter.rect_filled(
            shadow_rect,
            3.5,
            Color32::from_rgba_unmultiplied(4, 6, 10, 175),
        );

        let outer_body = if resp.hovered() || resp.dragged() {
            Color32::from_rgb(76, 85, 100)
        } else if selected {
            Color32::from_rgb(62, 72, 86)
        } else {
            Color32::from_rgb(52, 59, 71)
        };
        painter.rect_filled(cap_rect, 3.5, outer_body);

        // Concave inner finger-saddle band.
        let saddle_rect = Rect::from_center_size(
            cap_rect.center(),
            Vec2::new(cap_w - 3.0, cap_h * 0.54),
        );
        painter.rect_filled(saddle_rect, 1.5, Color32::from_rgb(33, 38, 47));

        // Top & bottom metallic bevel ridges.
        painter.line_segment(
            [
                egui::pos2(cap_rect.min.x + 2.5, cap_rect.min.y + 1.2),
                egui::pos2(cap_rect.max.x - 2.5, cap_rect.min.y + 1.2),
            ],
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 45)),
        );
        painter.line_segment(
            [
                egui::pos2(saddle_rect.min.x + 1.0, saddle_rect.max.y),
                egui::pos2(saddle_rect.max.x - 1.0, saddle_rect.max.y),
            ],
            Stroke::new(1.0, Color32::from_rgba_unmultiplied(255, 255, 255, 26)),
        );

        let cap_border = if selected {
            STRIP_FOCUS_BORDER
        } else {
            Color32::from_rgb(18, 21, 27)
        };
        painter.rect_stroke(cap_rect, 3.5, Stroke::new(1.0, cap_border), StrokeKind::Inside);

        // Illuminated center fader index line.
        let index_color = if selected { SIGNAL_MINT } else { TEXT_PRIMARY };
        painter.line_segment(
            [
                egui::pos2(cap_rect.min.x + 2.5, thumb_y),
                egui::pos2(cap_rect.max.x - 2.5, thumb_y),
            ],
            Stroke::new(1.8, index_color),
        );
    }

    resp
}

/// Draws vertical dB calibration ruler aligned to the LED bargraph meters.
pub fn draw_db_scale_ruler(ui: &mut egui::Ui, width: f32, height: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let painter = ui.painter();
    painter.rect_filled(rect, 4.0, BG_VOID);
    painter.rect_stroke(
        rect,
        4.0,
        Stroke::new(1.0, BORDER_SUBTLE),
        StrokeKind::Inside,
    );

    let top_pad = 7.0;
    let bot_pad = 2.5;
    let usable_h = (rect.height() - top_pad - bot_pad).max(16.0);
    let font_id = egui::FontId::monospace(8.5);
    for (db_mark, label) in [
        (0.0_f32, "0"),
        (-6.0, "6"),
        (-12.0, "12"),
        (-18.0, "18"),
        (-24.0, "24"),
        (-36.0, "36"),
        (-48.0, "48"),
    ] {
        let norm = ((db_mark + 60.0) / 60.0).clamp(0.0, 1.0);
        let y = rect.max.y - bot_pad - usable_h * norm;
        let is_hot = db_mark >= -6.0;
        painter.line_segment(
            [egui::pos2(rect.max.x - 4.5, y), egui::pos2(rect.max.x - 1.0, y)],
            Stroke::new(1.0, if is_hot { ACCENT_AMBER } else { BORDER_HAIRLINE }),
        );
        painter.text(
            egui::pos2(rect.max.x - 6.0, y),
            egui::Align2::RIGHT_CENTER,
            label,
            font_id.clone(),
            if db_mark == 0.0 { TEXT_SECONDARY } else { TEXT_MUTED },
        );
    }
}

/// Draws vertical rotated scribble-strip label reading upward along the mixer strip.
pub fn draw_rotated_vertical_text(
    ui: &egui::Ui,
    rect: Rect,
    text: &str,
    color: Color32,
    font_size: f32,
) {
    if !ui.is_rect_visible(rect) || text.is_empty() {
        return;
    }
    let font_id = egui::FontId::proportional(font_size);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font_id, color);
    let text_w = galley.size().x.min(rect.height() - 6.0);
    let pos = egui::pos2(
        rect.center().x - galley.size().y * 0.5,
        (rect.max.y - 4.0).max(rect.min.y + text_w + 4.0),
    );
    let clipped = ui.painter().with_clip_rect(rect);
    clipped.add(
        egui::epaint::TextShape::new(pos, galley, color)
            .with_angle(-std::f32::consts::FRAC_PI_2),
    );
}

/// Draws a physical catenary-draped TRS patch cable with ground shadow, braided jacket,
/// telemetry-reactive inner signal core, directional midpoint chevron, and machined plug boots.
pub fn draw_routing_cable(
    painter: &egui::Painter,
    from: Pos2,
    to: Pos2,
    active: bool,
    flavor: CableFlavor,
    signal_level: f32,
    gutter_drop: f32,
) {
    let horiz_dist = (to.x - from.x).abs();
    let natural_sag = (gutter_drop + horiz_dist * 0.055).clamp(14.0, 44.0);
    let cp1 = egui::pos2(from.x + (to.x - from.x) * 0.14, from.y + natural_sag);
    let cp2 = egui::pos2(to.x - (to.x - from.x) * 0.14, to.y + natural_sag);

    // 1. Offset physical ground shadow on the recessed patchbay deck.
    let shadow_shift = Vec2::new(0.0, 3.0);
    painter.add(egui::epaint::CubicBezierShape::from_points_stroke(
        [
            from + shadow_shift,
            cp1 + shadow_shift,
            cp2 + shadow_shift,
            to + shadow_shift,
        ],
        false,
        Color32::TRANSPARENT,
        Stroke::new(3.8, Color32::from_rgba_unmultiplied(3, 5, 8, 165)),
    ));

    let (jacket_color, core_color) = match (active, flavor) {
        (true, CableFlavor::AudioBus) => {
            let boost = (signal_level * 1.4).clamp(0.0, 1.0);
            let core = Color32::from_rgb(
                (76.0 + boost * 110.0) as u8,
                (226.0 + boost * 29.0) as u8,
                (152.0 + boost * 64.0) as u8,
            );
            (Color32::from_rgb(22, 118, 76), core)
        }
        (true, CableFlavor::SidechainKey) => {
            let boost = (signal_level * 1.4).clamp(0.0, 1.0);
            let core = Color32::from_rgb(
                (242.0 + boost * 13.0) as u8,
                (166.0 + boost * 56.0) as u8,
                (54.0 + boost * 72.0) as u8,
            );
            (Color32::from_rgb(132, 82, 22), core)
        }
        (false, _) => (
            Color32::from_rgb(46, 54, 66),
            Color32::from_rgb(86, 98, 114),
        ),
    };

    // 2. Braided outer cable jacket.
    painter.add(egui::epaint::CubicBezierShape::from_points_stroke(
        [from, cp1, cp2, to],
        false,
        Color32::TRANSPARENT,
        Stroke::new(3.2, jacket_color),
    ));

    // 3. Specular / signal-reactive inner conductor core.
    painter.add(egui::epaint::CubicBezierShape::from_points_stroke(
        [from, cp1, cp2, to],
        false,
        Color32::TRANSPARENT,
        Stroke::new(1.4, core_color),
    ));

    // 4. Midpoint signal-flow chevron pip at Bezier t = 0.5.
    let mid = cubic_bezier_midpoint(from, cp1, cp2, to);
    let tangent_x = if to.x >= from.x { 1.0 } else { -1.0 };
    if horiz_dist > 28.0 {
        let tip = egui::pos2(mid.x + tangent_x * 2.8, mid.y);
        painter.line_segment(
            [egui::pos2(mid.x - tangent_x * 2.2, mid.y - 2.4), tip],
            Stroke::new(1.4, core_color),
        );
        painter.line_segment(
            [egui::pos2(mid.x - tangent_x * 2.2, mid.y + 2.4), tip],
            Stroke::new(1.4, core_color),
        );
    }

    // 5. Molded TRS plug collars at source and destination jacks.
    for terminal in [from, to] {
        painter.circle_filled(terminal, 3.8, BG_VOID);
        painter.circle_filled(terminal, 2.7, core_color);
    }
}

fn cubic_bezier_midpoint(p0: Pos2, p1: Pos2, p2: Pos2, p3: Pos2) -> Pos2 {
    egui::pos2(
        0.125 * (p0.x + 3.0 * p1.x + 3.0 * p2.x + p3.x),
        0.125 * (p0.y + 3.0 * p1.y + 3.0 * p2.y + p3.y),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn relative_luminance(c: Color32) -> f64 {
        let chan = |v: u8| -> f64 {
            let s = (v as f64) / 255.0;
            if s <= 0.03928 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * chan(c.r()) + 0.7152 * chan(c.g()) + 0.0722 * chan(c.b())
    }

    fn contrast_ratio(fg: Color32, bg: Color32) -> f64 {
        let l1 = relative_luminance(fg);
        let l2 = relative_luminance(bg);
        let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
        (hi + 0.05) / (lo + 0.05)
    }

    #[test]
    fn studio_tokens_and_clamped_strip_tints_meet_wcag_aa() {
        for bg in [
            BG_VOID,
            BG_CHASSIS,
            BG_PANEL,
            BG_RACK_HEADER,
            STRIP_SURFACE,
            STRIP_SURFACE_ALT,
            SLOT_SURFACE,
            INSPECTOR_SURFACE,
            ACCENT_AMBER_DIM,
        ] {
            assert!(
                contrast_ratio(TEXT_PRIMARY, bg) >= 4.5,
                "TEXT_PRIMARY failed AA on {bg:?}"
            );
            assert!(
                contrast_ratio(TEXT_SECONDARY, bg) >= 4.5,
                "TEXT_SECONDARY failed AA on {bg:?}"
            );
            assert!(
                contrast_ratio(TEXT_MUTED, bg) >= 4.5,
                "TEXT_MUTED failed AA on {bg:?}: {:.2}",
                contrast_ratio(TEXT_MUTED, bg)
            );
        }

        // Even an extreme pure-white custom strip color must preserve >= 4.5:1 contrast for TEXT_MUTED.
        let extreme_strip = blend_strip_tint(STRIP_SURFACE, Some([255, 255, 255]), 1.0);
        let ratio = contrast_ratio(TEXT_MUTED, extreme_strip);
        assert!(
            ratio >= 4.5,
            "clamped strip tint must maintain >= 4.5:1 contrast, got {ratio:.2}"
        );
        assert!(contrast_ratio(TEXT_ON_ACCENT, ACCENT_AMBER) >= 4.5);
        assert!(contrast_ratio(TEXT_ON_ACCENT, SIGNAL_MINT) >= 4.5);
        assert!(contrast_ratio(TEXT_PRIMARY, AUDIO_RED_ACTIVE) >= 4.5);
        assert!(contrast_ratio(AUDIO_RED, AUDIO_RED_DIM) >= 4.5);
    }
}
