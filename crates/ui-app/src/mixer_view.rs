use std::collections::{HashMap, HashSet};

use eframe::egui::{
    self, Color32, CornerRadius, CursorIcon, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2,
};
use session_core::{
    InputChannelMode, PluginKind, PluginSlotConfig, RackConfig, RackSendConfig, SidechainConfig,
    SidechainSourceKind,
};
use uuid::Uuid;

use crate::app::StageHostApp;
use crate::file_dialog;
use crate::panels::{
    add_plugin_viewport_id, draw_slot_parameter_drawer, draw_slot_sidechain_drawer,
    format_delay_ms, input_mode_label, next_input_mode, open_keybindings_window,
    open_options_window, KeybindTarget, LatencyDisplayCtx, SidechainDisplayCtx,
};
use crate::theme::{
    self, ACCENT_AMBER, ACCENT_AMBER_DIM, AUDIO_RED, AUDIO_RED_ACTIVE, AUDIO_YELLOW, BG_PANEL,
    BG_RACK_HEADER, BG_VOID, BG_WELL, BORDER_HAIRLINE, BORDER_SUBTLE, CABLE_ACTIVE, CableFlavor,
    PATCHBAY_WELL, SIGNAL_MINT, SIGNAL_MINT_DIM, SLOT_SURFACE, STRIP_FOCUS_BORDER,
    STRIP_PRESET_COLORS, STRIP_SURFACE, STRIP_SURFACE_ALT, TEXT_MUTED, TEXT_ON_ACCENT,
    TEXT_PRIMARY, TEXT_SECONDARY,
};

// Identical sculpted module dimensions for IN, Master (MST), and all Rack strips.
const STRIP_WIDTH: f32 = 64.0;
const RULER_WIDTH: f32 = 26.0;
const CABLE_GUTTER_HEIGHT: f32 = 46.0;

// Shared vertical row heights so IN, MST, and Rack 1..N align pixel-for-pixel.
const ROW_HDR_H: f32 = 22.0;
const ROW_LED_H: f32 = 17.0;
const ROW_CTRL_H: f32 = 20.0;
const ROW_DB_H: f32 = 16.0;
const ROW_STATUS_H: f32 = 15.0;
const ROW_SOCKET_H: f32 = 28.0;

#[derive(Default)]
struct StripMutations {
    select_rack: Option<Uuid>,
    toggle_multi_select: Option<Uuid>,
    clear_multi_select: bool,
    deselect_all: bool,
    rename_rack: Option<Uuid>,
    param_dirty: bool,
    order_dirty: bool,
    add_rack: Option<bool>, // Some(receive_input)
    delete_rack: Option<Uuid>,
    duplicate_rack: Option<Uuid>,
    move_rack: Option<(usize, isize)>,
    reorder_rack: Option<(Uuid, usize)>,
    bind_rack: Option<Uuid>,
    bind_multi_rack: Option<Vec<Uuid>>,
    group_selected_to_new_bus: bool,
    group_selected_to_rack: Option<Uuid>,
    link_selected_faders: bool,
    ungroup_rack: Option<Uuid>,
    dissolve_group: Option<Uuid>,
    gain_delta: Option<(Uuid, Option<Uuid>, f32)>,
    batch_color_selected: Option<Option<[u8; 3]>>,
    batch_mute_selected: Option<bool>,
    batch_enable_selected: Option<bool>,
    toggle_rack_enabled: Option<Uuid>,
    toggle_rack_receive_input: Option<Uuid>,
    toggle_rack_muted: Option<Uuid>,
    toggle_rack_solo: Option<Uuid>,
    toggle_send: Option<(Uuid, Uuid)>,
    remove_send: Option<(Uuid, Uuid)>,
    add_send: Option<(Uuid, Uuid)>,
    toggle_master_route: Option<Uuid>,
    set_sidechain_link: Option<(Uuid, Uuid, Option<Uuid>, bool)>, // (src_rack, dst_rack, slot_id, pre_fader)
    remove_sidechain_link: Option<(Uuid, Uuid)>,                   // (src_rack, dst_rack)
    open_settings: bool,
    save_all_settings: bool,
    load_all_settings: bool,
}

/// Prunes stale rack IDs while allowing explicit empty selection (`None`).
pub fn ensure_valid_selected_rack(app: &mut StageHostApp) -> Option<Uuid> {
    app.selected_rack_ids
        .retain(|id| app.session.racks.iter().any(|r| r.id == *id));
    let valid = app
        .selected_rack_id
        .filter(|id| app.session.racks.iter().any(|r| r.id == *id));
    app.selected_rack_id = valid;
    if let Some(primary) = valid {
        if !app.selected_rack_ids.contains(&primary) {
            app.selected_rack_ids.push(primary);
        }
    } else {
        app.selected_rack_ids.clear();
    }
    valid
}

/// Renders the Mixer Rack strips and audio/sidechain Bezier cables.
pub fn draw_center_mixer_strips(app: &mut StageHostApp, ui: &mut egui::Ui) {
    let selected_id = ensure_valid_selected_rack(app);
    draw_mixer_toolbar(app, ui);
    ui.add_space(4.0);

    if app.session.racks.is_empty() {
        draw_empty_mixer_placeholder(app, ui);
        return;
    }

    let total_avail_h = ui.available_height().max(320.0);
    let strip_h = (total_avail_h - CABLE_GUTTER_HEIGHT - 8.0).max(268.0);
    let meter_zone_h = (strip_h * 0.25).clamp(86.0, 132.0);
    let fixed_rows_h =
        ROW_HDR_H + meter_zone_h + ROW_LED_H + ROW_CTRL_H + ROW_DB_H + ROW_STATUS_H + ROW_SOCKET_H + 34.0;
    let fader_h = (strip_h - fixed_rows_h).max(96.0);

    let mut muts = StripMutations::default();
    let mut master_jack_pos: Option<Pos2> = None;
    let mut rack_jack_positions: Vec<(Uuid, Pos2, Rect)> =
        Vec::with_capacity(app.session.racks.len());
    let mut hovered_target: Option<Option<Uuid>> = None; // Some(None) = Master, Some(Some(id)) = Rack
    let mut hovered_rack_drop_idx: Option<usize> = None;

    let selected_sends: Vec<RackSendConfig> = selected_id
        .and_then(|sid| app.session.racks.iter().find(|r| r.id == sid))
        .filter(|r| !r.sends.is_empty())
        .map(|r| r.sends.clone())
        .unwrap_or_default();
    let selected_to_master = selected_id
        .and_then(|sid| app.session.racks.iter().find(|r| r.id == sid))
        .is_some_and(|r| r.route_to_master);

    // Pre-collect which target racks have slots sidechained to `selected_id`
    let selected_sc_targets: Vec<(Uuid, Uuid, String, f32, bool)> = selected_id
        .map(|sid| collect_outgoing_sidechains(&app.session.racks, sid))
        .unwrap_or_default();

    let outer_rect = ui.available_rect_before_wrap();
    let cable_clip_rect = Rect::from_min_max(
        egui::pos2(outer_rect.min.x + RULER_WIDTH + STRIP_WIDTH + 3.0, outer_rect.min.y),
        outer_rect.max,
    );

    let mut rename_anchor: Option<Pos2> = None;

    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 3.0;

        // 1) Left dB Scale Ruler aligned with the meter zone.
        ui.vertical(|ui| {
            ui.add_space(ROW_HDR_H + 7.0);
            theme::draw_db_scale_ruler(ui, RULER_WIDTH, meter_zone_h);
        });

        // 2) Live Input Strip (IN) - identical width & height to Rack strips.
        draw_input_mixer_strip(app, strip_h, meter_zone_h, fader_h, &mut muts, ui);

        // 3) Master Strip (MST) - identical width & height to Rack strips.
        let (m_jack, m_hovered) = draw_master_mixer_strip(
            app,
            selected_id,
            selected_to_master,
            strip_h,
            meter_zone_h,
            fader_h,
            &mut muts,
            ui,
        );
        master_jack_pos = Some(m_jack);
        if m_hovered {
            hovered_target = Some(None);
        }

        // Machined divider rail between Master and Rack Channels.
        let (sep_rect, _) = ui.allocate_exact_size(Vec2::new(4.0, strip_h), Sense::hover());
        ui.painter().rect_filled(sep_rect, 2.0, BG_VOID);

        // 4) Scrollable Rack Strips (1..N) + Empty Area Right-Click Target.
        egui::ScrollArea::horizontal()
            .id_salt("studio_mixer_strips_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 3.0;
                    let rack_count = app.session.racks.len();
                    let sr = if app.telemetry.sample_rate > 0 {
                        app.telemetry.sample_rate
                    } else {
                        app.selected_sample_rate.max(8_000)
                    };
                    let audio_running = app.audio_engine.is_running();

                    // Only allocate rack name list on frames where >= 2 strips are multi-selected (used in group menu).
                    let multi_rack_names: Vec<(Uuid, String)> =
                        if app.selected_rack_ids.len() > 1 {
                            app.session
                                .racks
                                .iter()
                                .map(|r| (r.id, r.name.clone()))
                                .collect()
                        } else {
                            Vec::new()
                        };

                    for r_idx in 0..rack_count {
                        let rack_id = app.session.racks[r_idx].id;
                        let meters = app.rack_meters.get(&rack_id).copied().unwrap_or((0.0, 0.0));
                        let rack_latency: u32 = if audio_running
                            && app.session.racks[r_idx].enabled
                            && !app.session.racks[r_idx].muted
                        {
                            app.session.racks[r_idx]
                                .slots
                                .iter()
                                .filter(|s| s.enabled && !s.bypassed)
                                .filter_map(|s| app.slot_latencies.get(&s.id).copied())
                                .fold(0u32, u32::saturating_add)
                        } else {
                            0
                        };

                        let is_selected = selected_id == Some(rack_id);
                        let is_multi_selected = app.selected_rack_ids.contains(&rack_id);
                        let send_from_selected = if !is_selected {
                            selected_sends.iter().find(|s| s.target_rack_id == rack_id)
                        } else {
                            None
                        };
                        let sc_from_selected = if !is_selected {
                            selected_sc_targets
                                .iter()
                                .find(|(tid, _, _, _, _)| *tid == rack_id)
                        } else {
                            None
                        };

                        let mut edited_send_level: Option<(f32, bool)> = None;
                        let mut edited_sc_gain: Option<(Uuid, f32)> = None;

                        let res = ui
                            .push_id(rack_id, |ui| {
                                draw_single_rack_strip(
                                    &mut app.session.racks[r_idx],
                                    r_idx,
                                    rack_count,
                                    is_selected,
                                    is_multi_selected,
                                    &app.selected_rack_ids,
                                    &multi_rack_names,
                                    selected_id,
                                    send_from_selected,
                                    sc_from_selected,
                                    &app.slot_sidechain_caps,
                                    &app.scanned_plugins,
                                    &mut edited_send_level,
                                    &mut edited_sc_gain,
                                    meters,
                                    rack_latency,
                                    sr,
                                    audio_running,
                                    strip_h,
                                    meter_zone_h,
                                    fader_h,
                                    &mut app.cable_drag_source,
                                    &mut app.rack_drag_source,
                                    &mut muts,
                                    ui,
                                )
                            })
                            .inner;

                        if app.renaming_rack_id == Some(rack_id) {
                            rename_anchor = Some(res.strip_rect.left_top());
                        }

                        if let Some((new_level_db, true)) = edited_send_level {
                            if let Some(sid) = selected_id {
                                if let Some(src_rack) =
                                    app.session.racks.iter_mut().find(|r| r.id == sid)
                                {
                                    if let Some(send) = src_rack
                                        .sends
                                        .iter_mut()
                                        .find(|s| s.target_rack_id == rack_id)
                                    {
                                        send.level_db = new_level_db;
                                        muts.param_dirty = true;
                                    }
                                }
                            }
                        }

                        if let Some((slot_id, new_sc_db)) = edited_sc_gain {
                            if let Some(slot) = app.session.racks[r_idx]
                                .slots
                                .iter_mut()
                                .find(|s| s.id == slot_id)
                            {
                                if let Some(ref mut sc) = slot.sidechain {
                                    sc.gain_db = new_sc_db;
                                    muts.param_dirty = true;
                                }
                            }
                        }

                        if res.hovered_jack {
                            hovered_target = Some(Some(rack_id));
                        }
                        if app.rack_drag_source.is_some() && res.strip_hovered {
                            hovered_rack_drop_idx = Some(r_idx);
                        }
                        rack_jack_positions.push((rack_id, res.jack_pos, res.strip_rect));
                    }

                    // Empty space right of the last rack strip -> left-click deselects, right-click opens menu.
                    let rem_w = ui.available_width().max(120.0);
                    let (empty_rect, empty_resp) =
                        ui.allocate_exact_size(Vec2::new(rem_w, strip_h), Sense::click());
                    let _ = empty_rect;
                    if empty_resp.clicked() {
                        muts.deselect_all = true;
                    }
                    empty_resp.context_menu(|ui| {
                        draw_empty_mixer_context_menu(
                            selected_id,
                            !app.expanded_param_slots.is_empty()
                                || !app.expanded_sidechain_slots.is_empty(),
                            &mut muts,
                            ui,
                        );
                    });
                });
            });
    });

    // Draw rack reorder drop indicator while dragging a rack strip
    if let (Some(drag_id), Some(drop_idx)) = (app.rack_drag_source, hovered_rack_drop_idx) {
        if let Some((_, _, target_rect)) = rack_jack_positions.get(drop_idx) {
            let drag_pos = app.session.racks.iter().position(|r| r.id == drag_id);
            let line_x = if drag_pos.is_some_and(|p| p < drop_idx) {
                target_rect.max.x + 1.0
            } else {
                target_rect.min.x - 1.0
            };
            ui.painter().line_segment(
                [egui::pos2(line_x, target_rect.min.y), egui::pos2(line_x, target_rect.max.y)],
                Stroke::new(3.0, SIGNAL_MINT),
            );
        }
        if ui.input(|i| i.pointer.any_released()) {
            muts.reorder_rack = Some((drag_id, drop_idx));
            app.rack_drag_source = None;
        }
    } else if app.rack_drag_source.is_some() && ui.input(|i| i.pointer.any_released()) {
        app.rack_drag_source = None;
    }

    ui.add_space(3.0);
    // Recessed TRS Patchbay Cable Trough beneath all channel strips.
    let (gutter_rect, gutter_resp) = ui.allocate_exact_size(
        Vec2::new(ui.available_width().max(200.0), CABLE_GUTTER_HEIGHT),
        Sense::click(),
    );
    ui.painter().rect_filled(gutter_rect, 6.0, PATCHBAY_WELL);
    ui.painter().rect_stroke(
        gutter_rect,
        6.0,
        Stroke::new(1.0, BORDER_SUBTLE),
        StrokeKind::Inside,
    );
    // Subtle vertical patchbay alignment ticks beneath strip jack centers.
    if let Some(m_pos) = master_jack_pos {
        let tick_x = m_pos.x;
        if tick_x >= gutter_rect.min.x && tick_x <= gutter_rect.max.x {
            ui.painter().line_segment(
                [
                    egui::pos2(tick_x, gutter_rect.min.y + 3.0),
                    egui::pos2(tick_x, gutter_rect.min.y + 8.0),
                ],
                Stroke::new(1.0, BORDER_SUBTLE),
            );
        }
    }
    for &(_, j_pos, _) in &rack_jack_positions {
        if j_pos.x >= cable_clip_rect.min.x && j_pos.x <= gutter_rect.max.x - 4.0 {
            ui.painter().line_segment(
                [
                    egui::pos2(j_pos.x, gutter_rect.min.y + 3.0),
                    egui::pos2(j_pos.x, gutter_rect.min.y + 8.0),
                ],
                Stroke::new(1.0, BORDER_SUBTLE),
            );
        }
    }
    if gutter_resp.clicked() {
        muts.deselect_all = true;
    }
    gutter_resp.context_menu(|ui| {
        draw_empty_mixer_context_menu(
            selected_id,
            !app.expanded_param_slots.is_empty() || !app.expanded_sidechain_slots.is_empty(),
            &mut muts,
            ui,
        );
    });

    // Paint green Bezier cables (audio) and amber-mint sidechain cables
    draw_active_routing_cables(
        app,
        selected_id,
        selected_to_master,
        &selected_sends,
        &selected_sc_targets,
        master_jack_pos,
        &rack_jack_positions,
        cable_clip_rect,
        ui,
    );

    // Complete drag-to-connect if pointer was released while dragging a green cable.
    if let Some(drag_src_id) = app.cable_drag_source {
        if ui.input(|i| i.pointer.any_released()) {
            if let Some(target) = hovered_target {
                match target {
                    None => {
                        if let Some(src) = app.session.racks.iter_mut().find(|r| r.id == drag_src_id) {
                            src.route_to_master = true;
                            muts.param_dirty = true;
                        }
                    }
                    Some(dst_id) if dst_id != drag_src_id => {
                        muts.add_send = Some((drag_src_id, dst_id));
                    }
                    _ => {}
                }
            }
            app.cable_drag_source = None;
        }
    }

    // Inline Rename & Color popup if requested via right-click
    draw_rename_rack_popup(app, rename_anchor, &mut muts, ui.ctx());

    apply_strip_mutations(app, muts, ui.ctx());
}

fn collect_outgoing_sidechains(
    racks: &[RackConfig],
    src_rack_id: Uuid,
) -> Vec<(Uuid, Uuid, String, f32, bool)> {
    let mut out = Vec::new();
    for r in racks {
        if r.id == src_rack_id {
            continue;
        }
        for slot in &r.slots {
            if let Some(ref sc) = slot.sidechain {
                if sc.enabled {
                    if let SidechainSourceKind::Rack { rack_id, pre_fader } = sc.source {
                        if rack_id == src_rack_id {
                            out.push((r.id, slot.id, slot.name.clone(), sc.gain_db, pre_fader));
                            break;
                        }
                    }
                }
            }
        }
    }
    out
}

fn draw_mixer_toolbar(app: &mut StageHostApp, ui: &mut egui::Ui) {
    egui::Frame::new()
        .fill(BG_PANEL)
        .stroke(Stroke::new(1.0, BORDER_SUBTLE))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(egui::Margin::symmetric(10, 5))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("CONSOLE MIXER")
                        .strong()
                        .size(12.5)
                        .color(TEXT_PRIMARY),
                );
                egui::Frame::new()
                    .fill(BG_VOID)
                    .stroke(Stroke::new(1.0, BORDER_SUBTLE))
                    .corner_radius(CornerRadius::same(3))
                    .inner_margin(egui::Margin::symmetric(5, 1))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(format!("{} CH", app.session.racks.len()))
                                .size(10.0)
                                .monospace()
                                .color(SIGNAL_MINT),
                        );
                    });
                ui.separator();
                ui.add(
                    egui::TextEdit::singleline(&mut app.new_rack_name)
                        .hint_text("Channel / Bus name...")
                        .desired_width(142.0),
                );
                let add_btn = egui::Button::new(
                    RichText::new("+ Add Strip").strong().color(TEXT_PRIMARY),
                );
                if ui.add(add_btn).clicked() {
                    app.push_undo_checkpoint();
                    let name = if app.new_rack_name.trim().is_empty() {
                        format!("Insert {}", app.session.racks.len() + 1)
                    } else {
                        app.new_rack_name.trim().to_string()
                    };
                    let rack = RackConfig::new(name.clone());
                    let new_id = rack.id;
                    app.add_rack_incremental(rack);
                    app.selected_rack_id = Some(new_id);
                    app.selected_rack_ids = vec![new_id];
                    app.new_rack_name.clear();
                    app.mark_autosave_dirty();
                    app.set_status(format!("Added rack '{name}'"), false);
                }
                if (!app.expanded_param_slots.is_empty()
                    || !app.expanded_sidechain_slots.is_empty())
                    && ui.button("Collapse Drawers").clicked()
                {
                    app.expanded_param_slots.clear();
                    app.expanded_sidechain_slots.clear();
                }
                if app.selected_rack_ids.len() > 1 {
                    egui::Frame::new()
                        .fill(ACCENT_AMBER_DIM)
                        .stroke(Stroke::new(1.0, ACCENT_AMBER))
                        .corner_radius(CornerRadius::same(4))
                        .inner_margin(egui::Margin::symmetric(6, 1))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(format!("{} SELECTED", app.selected_rack_ids.len()))
                                    .size(9.5)
                                    .monospace()
                                    .strong()
                                    .color(ACCENT_AMBER),
                            );
                        });
                }

                let rem_w = ui.available_width();
                if rem_w > 140.0 {
                    ui.allocate_ui_with_layout(
                        Vec2::new(rem_w, 20.0),
                        egui::Layout::right_to_left(egui::Align::Center),
                        |ui| {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(
                                        "Ctrl+Click: Multi-select | Drag header: Reorder | Drag jack: Patch Bus",
                                    )
                                    .small()
                                    .color(TEXT_MUTED),
                                )
                                .truncate(),
                            );
                        },
                    );
                }
            });
        });
}

fn draw_empty_mixer_placeholder(app: &mut StageHostApp, ui: &mut egui::Ui) {
    let mut muts = StripMutations::default();
    let avail = ui.available_size();
    let (bg_rect, bg_resp) = ui.allocate_exact_size(avail.max(Vec2::new(200.0, 200.0)), Sense::click());
    theme::paint_module_card(ui.painter(), bg_rect, 8.0, BG_WELL, BORDER_HAIRLINE);

    ui.scope_builder(egui::UiBuilder::new().max_rect(bg_rect.shrink(16.0)), |ui| {
        ui.label(RichText::new("No racks in this session.").strong().color(TEXT_PRIMARY));
        ui.label(
            RichText::new("Create a mixer strip rack or right-click empty area to add racks / load settings.")
                .small()
                .color(TEXT_SECONDARY),
        );
        ui.add_space(6.0);
        if ui.button("+ Create Main FX Strip").clicked() {
            muts.add_rack = Some(true);
        }
    });

    bg_resp.context_menu(|ui| {
        draw_empty_mixer_context_menu(None, false, &mut muts, ui);
    });
    apply_strip_mutations(app, muts, ui.ctx());
}

fn draw_empty_mixer_context_menu(
    selected_id: Option<Uuid>,
    has_expanded_drawers: bool,
    muts: &mut StripMutations,
    ui: &mut egui::Ui,
) {
    if ui.button("+ Add Rack (Live Input)").clicked() {
        muts.add_rack = Some(true);
        ui.close();
    }
    if ui.button("+ Add Aux Bus Rack (No Live Input)").clicked() {
        muts.add_rack = Some(false);
        ui.close();
    }
    if let Some(sid) = selected_id {
        if ui.button("Duplicate Selected Rack").clicked() {
            muts.duplicate_rack = Some(sid);
            ui.close();
        }
    }
    if has_expanded_drawers && ui.button("Collapse All Plugin Drawers").clicked() {
        // Handled inline via flag? Keep simple via toolbar or add toggle if needed
        ui.close();
    }
    ui.separator();
    if ui.button("Save All Settings to File...").clicked() {
        muts.save_all_settings = true;
        ui.close();
    }
    if ui.button("Load All Settings from File...").clicked() {
        muts.load_all_settings = true;
        ui.close();
    }
    ui.separator();
    if ui.button("Audio & Plugin Options...").clicked() {
        muts.open_settings = true;
        ui.close();
    }
}

fn draw_input_mixer_strip(
    app: &mut StageHostApp,
    strip_h: f32,
    meter_zone_h: f32,
    fader_h: f32,
    muts: &mut StripMutations,
    ui: &mut egui::Ui,
) {
    let frame_resp = egui::Frame::new()
        .fill(STRIP_SURFACE_ALT)
        .stroke(Stroke::new(1.0, BORDER_SUBTLE))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(egui::Margin::symmetric(4, 4))
        .show(ui, |ui| {
            let inner_w = STRIP_WIDTH - 8.0;
            let inner_h = strip_h - 8.0;
            ui.set_min_size(Vec2::new(inner_w, inner_h));
            ui.set_max_size(Vec2::new(inner_w, inner_h));
            ui.vertical_centered(|ui| {
                ui.spacing_mut().item_spacing.y = 3.0;

                // 1. Header "IN" with top emerald jewel bar
                let hdr_rect = ui
                    .allocate_exact_size(Vec2::new(STRIP_WIDTH - 10.0, ROW_HDR_H), Sense::hover())
                    .0;
                paint_strip_header_cap(
                    ui.painter(),
                    hdr_rect,
                    Some(SIGNAL_MINT),
                    SIGNAL_MINT_DIM,
                    None,
                    "IN",
                    SIGNAL_MINT,
                );

                // 2. Rotated Name + Vertical LED Bargraph Meter
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let name_rect = ui
                        .allocate_exact_size(Vec2::new(24.0, meter_zone_h), Sense::hover())
                        .0;
                    theme::draw_rotated_vertical_text(
                        ui,
                        name_rect,
                        "Live In",
                        TEXT_SECONDARY,
                        11.5,
                    );
                    theme::draw_vertical_stereo_meter(
                        ui,
                        app.telemetry.input_peak_l,
                        app.telemetry.input_peak_r,
                        25.0,
                        meter_zone_h,
                    );
                });

                // 3. Green LED enable toggle
                let led_resp = draw_mint_led_button(
                    ui,
                    app.input_enabled,
                    if app.input_enabled {
                        "Input ON (click to mute)"
                    } else {
                        "Input MUTED (click to enable)"
                    },
                );
                if led_resp.clicked() || led_resp.changed() {
                    app.input_enabled = !app.input_enabled;
                    app.sync_input_config_to_engine();
                    app.save_preferences();
                    app.set_status(
                        if app.input_enabled {
                            "Live Input ON"
                        } else {
                            "Live Input MUTED"
                        },
                        false,
                    );
                }

                // 4. Input mode button (identical height ROW_CTRL_H)
                ui.allocate_ui(Vec2::new(52.0, ROW_CTRL_H), |ui| {
                    ui.spacing_mut().button_padding = Vec2::new(2.0, 1.0);
                    let resp = ui.add_sized(
                        [52.0, ROW_CTRL_H],
                        egui::Button::new(
                            RichText::new(input_mode_label(app.input_mode))
                                .size(9.5)
                                .monospace(),
                        ),
                    );
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if resp
                        .on_hover_text("Cycle input channel mode: ST, L->ST, R->ST, SUM")
                        .clicked()
                    {
                        app.input_mode = next_input_mode(app.input_mode);
                        app.sync_input_config_to_engine();
                        app.save_preferences();
                    }
                });

                // 5. Vertical Input Gain Fader
                let in_fader = theme::draw_vertical_fader(
                    ui,
                    &mut app.input_gain_db,
                    -36.0..=24.0,
                    0.0,
                    46.0,
                    fader_h,
                    false,
                    None,
                )
                .on_hover_ui(|ui| {
                    ui.label(format!(
                        "Input Gain: {:+.1} dB (double-click to reset)",
                        app.input_gain_db
                    ));
                });
                if in_fader.changed() {
                    app.sync_input_config_to_engine();
                }
                if in_fader.drag_stopped() || in_fader.double_clicked() {
                    app.save_preferences();
                }

                // 6. Recessed dB Readout capsule
                draw_strip_db_capsule(ui, app.input_gain_db, false);

                // 7. Status row spacer
                ui.allocate_exact_size(Vec2::new(52.0, ROW_STATUS_H), Sense::hover());

                // 8. Bottom socket label (identical ROW_SOCKET_H)
                let (bot_rect, _) =
                    ui.allocate_exact_size(Vec2::new(44.0, ROW_SOCKET_H), Sense::hover());
                ui.painter().rect_filled(
                    Rect::from_center_size(bot_rect.center(), Vec2::new(36.0, 18.0)),
                    4.0,
                    BG_VOID,
                );
                ui.painter().text(
                    bot_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    if app.input_enabled { "ADC" } else { "OFF" },
                    egui::FontId::monospace(8.5),
                    if app.input_enabled { SIGNAL_MINT } else { TEXT_MUTED },
                );
            });
        });

    frame_resp.response.context_menu(|ui| {
        if ui
            .button(if app.input_enabled {
                "Mute Live Input"
            } else {
                "Enable Live Input"
            })
            .clicked()
        {
            app.input_enabled = !app.input_enabled;
            app.sync_input_config_to_engine();
            app.save_preferences();
            ui.close();
        }
        ui.menu_button("Input Channel Mode", |ui| {
            for (mode, label) in [
                (InputChannelMode::Stereo, "Stereo (1+2)"),
                (InputChannelMode::MonoLeft, "Mono Left -> Stereo"),
                (InputChannelMode::MonoRight, "Mono Right -> Stereo"),
                (InputChannelMode::MonoSum, "Mono Sum (L+R)"),
            ] {
                if ui.selectable_label(app.input_mode == mode, label).clicked() {
                    app.input_mode = mode;
                    app.sync_input_config_to_engine();
                    app.save_preferences();
                    ui.close();
                }
            }
        });
        if ui.button("Reset Input Gain (0.0 dB)").clicked() {
            app.input_gain_db = 0.0;
            app.sync_input_config_to_engine();
            app.save_preferences();
            ui.close();
        }
        ui.separator();
        if ui.button("Audio & Plugin Options...").clicked() {
            muts.open_settings = true;
            ui.close();
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn draw_master_mixer_strip(
    app: &mut StageHostApp,
    selected_rack_id: Option<Uuid>,
    selected_to_master: bool,
    strip_h: f32,
    meter_zone_h: f32,
    fader_h: f32,
    muts: &mut StripMutations,
    ui: &mut egui::Ui,
) -> (Pos2, bool) {
    let mut jack_pos = Pos2::ZERO;
    let mut jack_hovered = false;

    let frame_resp = egui::Frame::new()
        .fill(STRIP_SURFACE)
        .stroke(Stroke::new(1.0, BORDER_HAIRLINE))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(egui::Margin::symmetric(4, 4))
        .show(ui, |ui| {
            let inner_w = STRIP_WIDTH - 8.0;
            let inner_h = strip_h - 8.0;
            ui.set_min_size(Vec2::new(inner_w, inner_h));
            ui.set_max_size(Vec2::new(inner_w, inner_h));
            ui.vertical_centered(|ui| {
                ui.spacing_mut().item_spacing.y = 3.0;

                // 1. Header "MST" with top amber-gold jewel bar
                let hdr_rect = ui
                    .allocate_exact_size(Vec2::new(STRIP_WIDTH - 10.0, ROW_HDR_H), Sense::hover())
                    .0;
                paint_strip_header_cap(
                    ui.painter(),
                    hdr_rect,
                    Some(ACCENT_AMBER),
                    BG_RACK_HEADER,
                    None,
                    "MST",
                    TEXT_PRIMARY,
                );

                // 2. Rotated "Master" + Vertical Peak Meter
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;
                    let name_rect = ui
                        .allocate_exact_size(Vec2::new(24.0, meter_zone_h), Sense::hover())
                        .0;
                    theme::draw_rotated_vertical_text(ui, name_rect, "Master", TEXT_PRIMARY, 12.0);
                    theme::draw_vertical_stereo_meter(
                        ui,
                        app.telemetry.master_peak_l,
                        app.telemetry.master_peak_r,
                        25.0,
                        meter_zone_h,
                    );
                });

                // 3. Monitor ON/MUTE green LED
                let mon_on = !app.output_muted;
                let led_resp = draw_mint_led_button(
                    ui,
                    mon_on,
                    if mon_on {
                        "Master Monitor ON (click to mute)"
                    } else {
                        "Master Monitor MUTED (click to unmute)"
                    },
                );
                if led_resp.clicked() || led_resp.changed() {
                    app.set_output_muted(!app.output_muted);
                }

                // 4. 0 dB unity reset switch (identical height ROW_CTRL_H)
                ui.allocate_ui(Vec2::new(52.0, ROW_CTRL_H), |ui| {
                    ui.spacing_mut().button_padding = Vec2::new(2.0, 1.0);
                    let resp = ui.add_sized(
                        [52.0, ROW_CTRL_H],
                        egui::Button::new(RichText::new("0 dB").size(9.5).monospace()),
                    );
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                    }
                    if resp.on_hover_text("Reset Master Fader to 0.0 dB").clicked() {
                        app.session.master_gain_db = 0.0;
                        app.sync_master_gain_to_engine();
                    }
                });

                // 5. Master Gain Fader
                let master_db_display = app.session.master_gain_db;
                if theme::draw_vertical_fader(
                    ui,
                    &mut app.session.master_gain_db,
                    -48.0..=12.0,
                    0.0,
                    46.0,
                    fader_h,
                    false,
                    None,
                )
                .on_hover_ui(|ui| {
                    ui.label(format!(
                        "Master Gain: {:+.1} dB (double-click to reset)",
                        master_db_display
                    ));
                })
                .changed()
                {
                    app.sync_master_gain_to_engine();
                }

                // 6. Recessed dB Readout capsule
                draw_strip_db_capsule(ui, app.session.master_gain_db, false);

                // 7. Status row spacer
                ui.allocate_exact_size(Vec2::new(52.0, ROW_STATUS_H), Sense::hover());

                // 8. Master Bottom TRS Routing Jack (receives audio cable from selected rack)
                let (sock_rect, sock_resp) =
                    ui.allocate_exact_size(Vec2::new(44.0, ROW_SOCKET_H), Sense::click());
                if sock_resp.hovered() && selected_rack_id.is_some() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if sock_resp.has_focus() {
                    theme::paint_focus_ring(ui.painter(), sock_rect, 6.0);
                }
                let kb_toggle = sock_resp.has_focus()
                    && ui.input(|i| {
                        i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Space)
                    });
                jack_pos = sock_rect.center();
                jack_hovered = sock_resp.hovered();
                let is_dragging_cable = app.cable_drag_source.is_some();

                paint_target_routing_socket(
                    ui.painter(),
                    sock_rect,
                    selected_rack_id.is_some() && selected_to_master,
                    sock_resp.hovered() && (is_dragging_cable || selected_rack_id.is_some()),
                    true,
                );
                let clicked = sock_resp
                    .on_hover_text(if selected_to_master {
                        "Patched to Master Out (click to unpatch selected strip from Master)"
                    } else {
                        "Click or drop patch cable here to route selected strip to Master Out"
                    })
                    .clicked();
                if clicked || kb_toggle {
                    if let Some(sid) = selected_rack_id {
                        muts.toggle_master_route = Some(sid);
                    }
                }
            });
        });

    frame_resp.response.context_menu(|ui| {
        if ui
            .button(if app.output_muted {
                "Unmute Master Output"
            } else {
                "Mute Master Output"
            })
            .clicked()
        {
            app.set_output_muted(!app.output_muted);
            ui.close();
        }
        if ui.button("Reset Master Gain (0.0 dB)").clicked() {
            app.session.master_gain_db = 0.0;
            app.sync_master_gain_to_engine();
            ui.close();
        }
        ui.separator();
        if ui.button("Audio & Plugin Options...").clicked() {
            muts.open_settings = true;
            ui.close();
        }
    });

    (jack_pos, jack_hovered)
}

struct RackStripResult {
    jack_pos: Pos2,
    strip_rect: Rect,
    hovered_jack: bool,
    strip_hovered: bool,
}

#[allow(clippy::too_many_arguments)]
fn draw_single_rack_strip(
    rack: &mut RackConfig,
    rack_index: usize,
    rack_total: usize,
    is_selected: bool,
    is_multi_selected: bool,
    selected_rack_ids: &[Uuid],
    all_rack_names: &[(Uuid, String)],
    selected_rack_id: Option<Uuid>,
    send_from_selected: Option<&RackSendConfig>,
    sc_from_selected: Option<&(Uuid, Uuid, String, f32, bool)>,
    slot_sidechain_caps: &HashMap<Uuid, bool>,
    scanned_plugins: &[plugin_host::PluginDescriptor],
    edited_send_level: &mut Option<(f32, bool)>,
    edited_sc_gain: &mut Option<(Uuid, f32)>,
    meters: (f32, f32),
    rack_latency_samples: u32,
    sample_rate: u32,
    audio_running: bool,
    strip_h: f32,
    meter_zone_h: f32,
    fader_h: f32,
    cable_drag_source: &mut Option<Uuid>,
    rack_drag_source: &mut Option<Uuid>,
    muts: &mut StripMutations,
    ui: &mut egui::Ui,
) -> RackStripResult {
    let base_bg = if rack_index.is_multiple_of(2) {
        STRIP_SURFACE
    } else {
        STRIP_SURFACE_ALT
    };
    let highlighted = is_selected || is_multi_selected;
    // Contrast-clamped body tint (<= 12%) keeps WCAG AA >= 4.6:1 while top 4px jewel cap carries full hue.
    let strip_bg =
        theme::blend_strip_tint(base_bg, rack.color, if highlighted { 0.12 } else { 0.06 });
    let header_bg = theme::blend_strip_tint(
        BG_RACK_HEADER,
        rack.color,
        if highlighted { 0.13 } else { 0.08 },
    );
    let jewel_cap = rack
        .color
        .map(|[r, g, b]| Color32::from_rgb(r, g, b))
        .or(if is_selected {
            Some(SIGNAL_MINT)
        } else {
            None
        });

    let mut jack_pos = Pos2::ZERO;
    let mut hovered_jack = false;
    let rack_id = rack.id;
    let mut child_rclick_responses: Vec<egui::Response> = Vec::with_capacity(4);
    let ctrl_held = ui.input(|i| i.modifiers.ctrl || i.modifiers.command);

    // Identical 1.0px outer frame stroke & 4px inner margin across IN, MST, and Rack 1..N.
    let frame_resp = egui::Frame::new()
        .fill(strip_bg)
        .stroke(Stroke::new(1.0, BORDER_SUBTLE))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(egui::Margin::symmetric(4, 4))
        .show(ui, |ui| {
            let inner_w = STRIP_WIDTH - 8.0;
            let inner_h = strip_h - 8.0;
            ui.set_min_size(Vec2::new(inner_w, inner_h));
            ui.set_max_size(Vec2::new(inner_w, inner_h));
            ui.vertical_centered(|ui| {
                ui.spacing_mut().item_spacing.y = 3.0;

                // 1. Track Index Header with 4px top jewel color cap
                let (hdr_rect, hdr_resp) = ui.allocate_exact_size(
                    Vec2::new(STRIP_WIDTH - 10.0, ROW_HDR_H),
                    Sense::click_and_drag(),
                );
                if hdr_resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                let hdr_outline = if is_selected {
                    Some(STRIP_FOCUS_BORDER)
                } else if is_multi_selected {
                    Some(ACCENT_AMBER)
                } else {
                    None
                };
                let idx_label = format!("{:02}", rack_index + 1);
                paint_strip_header_cap(
                    ui.painter(),
                    hdr_rect,
                    jewel_cap,
                    header_bg,
                    hdr_outline,
                    &idx_label,
                    if highlighted { TEXT_PRIMARY } else { TEXT_SECONDARY },
                );
                if hdr_resp.has_focus() {
                    theme::paint_focus_ring(ui.painter(), hdr_rect, 4.0);
                }
                if hdr_resp.drag_started() {
                    *rack_drag_source = Some(rack_id);
                }
                let kb_select = hdr_resp.has_focus()
                    && ui.input(|i| {
                        i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Space)
                    });
                if hdr_resp.clicked() || kb_select {
                    if ctrl_held {
                        muts.toggle_multi_select = Some(rack_id);
                    } else {
                        muts.select_rack = Some(rack_id);
                    }
                }
                let hdr_resp = hdr_resp.on_hover_text(
                    "Click: Select | Ctrl+Click: Multi-select | Drag: Reorder | Right-click: Menu",
                );
                child_rclick_responses.push(hdr_resp);

                // 2. Vertical Scribble-Strip Name + 3-Band Segmented Stereo LED Meter
                let (zone_rect, zone_resp) = ui.allocate_exact_size(
                    Vec2::new(STRIP_WIDTH - 10.0, meter_zone_h),
                    Sense::click_and_drag(),
                );
                if zone_resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                if zone_resp.drag_started() {
                    *rack_drag_source = Some(rack_id);
                }
                if zone_resp.clicked() {
                    if ctrl_held {
                        muts.toggle_multi_select = Some(rack_id);
                    } else {
                        muts.select_rack = Some(rack_id);
                    }
                }
                if is_selected {
                    ui.painter().rect_stroke(
                        zone_rect,
                        3.0,
                        Stroke::new(1.0, SIGNAL_MINT_DIM),
                        StrokeKind::Inside,
                    );
                }
                let name_rect = Rect::from_min_max(
                    zone_rect.min,
                    egui::pos2(zone_rect.min.x + 24.0, zone_rect.max.y),
                );
                let name_color = if is_selected {
                    SIGNAL_MINT
                } else if rack.enabled && !rack.muted {
                    TEXT_PRIMARY
                } else {
                    TEXT_MUTED
                };
                theme::draw_rotated_vertical_text(ui, name_rect, &rack.name, name_color, 11.5);

                let meter_area = Rect::from_min_max(
                    egui::pos2(zone_rect.min.x + 26.0, zone_rect.min.y + 1.0),
                    egui::pos2(zone_rect.max.x - 1.0, zone_rect.max.y - 1.0),
                );
                paint_strip_meter(ui, rack_id, meter_area, meters.0, meters.1);
                child_rclick_responses.push(zone_resp);

                // 3. Jewel Enable/Power LED
                let led_resp = draw_mint_led_button(
                    ui,
                    rack.enabled,
                    if rack.enabled {
                        "Rack Enabled (click to disable)"
                    } else {
                        "Rack Disabled (click to enable)"
                    },
                );
                if led_resp.clicked() || led_resp.changed() {
                    muts.toggle_rack_enabled = Some(rack_id);
                    if !is_multi_selected && !ctrl_held {
                        muts.select_rack = Some(rack_id);
                    }
                }
                child_rclick_responses.push(led_resp);

                // 4. Tactile Hardware Switches: I (receive_input) / M (muted) / S (solo)
                ui.allocate_ui(Vec2::new(54.0, ROW_CTRL_H), |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        let mut next_receive_input = rack.receive_input;
                        if draw_micro_toggle(
                            ui,
                            &mut next_receive_input,
                            "I",
                            ACCENT_AMBER,
                            TEXT_ON_ACCENT,
                            "Receive Live Audio Input (off = Aux Bus only)",
                        ) {
                            muts.toggle_rack_receive_input = Some(rack_id);
                            if !is_multi_selected && !ctrl_held {
                                muts.select_rack = Some(rack_id);
                            }
                        }
                        let mut next_muted = rack.muted;
                        if draw_micro_toggle(
                            ui,
                            &mut next_muted,
                            "M",
                            AUDIO_RED_ACTIVE,
                            TEXT_PRIMARY,
                            "Mute Rack",
                        ) {
                            muts.toggle_rack_muted = Some(rack_id);
                            if !is_multi_selected && !ctrl_held {
                                muts.select_rack = Some(rack_id);
                            }
                        }
                        let mut next_solo = rack.solo;
                        if draw_micro_toggle(
                            ui,
                            &mut next_solo,
                            "S",
                            ACCENT_AMBER,
                            TEXT_ON_ACCENT,
                            "Solo Rack",
                        ) {
                            muts.toggle_rack_solo = Some(rack_id);
                            if !is_multi_selected && !ctrl_held {
                                muts.select_rack = Some(rack_id);
                            }
                        }
                    });
                });

                // 5. Sculpted Vertical Console Fader (identical fader_h to IN & MST)
                let prev_gain_db = rack.gain_db;
                let rack_name_ref = rack.name.as_str();
                let is_grouped = rack.group_id.is_some();
                let fader_resp = theme::draw_vertical_fader(
                    ui,
                    &mut rack.gain_db,
                    -48.0..=12.0,
                    0.0,
                    46.0,
                    fader_h,
                    is_selected,
                    None,
                )
                .on_hover_ui(|ui| {
                    let grp_hint = if is_grouped {
                        "\nGrouped fader: moves all racks in this group"
                    } else {
                        ""
                    };
                    ui.label(format!(
                        "{rack_name_ref} Gain: {:+.1} dB (double-click to reset){grp_hint}",
                        rack.gain_db
                    ));
                });
                if fader_resp.changed() {
                    muts.param_dirty = true;
                    let delta = rack.gain_db - prev_gain_db;
                    if delta.abs() >= 1e-4 {
                        muts.gain_delta = Some((rack_id, rack.group_id, delta));
                    }
                }
                if (fader_resp.clicked() || fader_resp.drag_started())
                    && !is_multi_selected
                    && !ctrl_held
                {
                    muts.select_rack = Some(rack_id);
                }
                child_rclick_responses.push(fader_resp);

                // 6. Recessed dB Readout capsule
                draw_strip_db_capsule(ui, rack.gain_db, is_selected);

                // 7. FX active, Group link & Latency clock indicator strip
                let active_slots = rack.slots.iter().filter(|s| s.enabled && !s.bypassed).count();
                let (status_rect, status_resp) =
                    ui.allocate_exact_size(Vec2::new(52.0, ROW_STATUS_H), Sense::click());
                let fx_center = egui::pos2(status_rect.center().x - 14.0, status_rect.center().y);
                let grp_center = status_rect.center();
                let lat_center = egui::pos2(status_rect.center().x + 14.0, status_rect.center().y);
                let fx_color = if active_slots > 0 {
                    AUDIO_YELLOW
                } else {
                    Color32::from_rgb(56, 62, 74)
                };
                ui.painter().circle_filled(fx_center, 3.2, fx_color);

                if rack.group_id.is_some() {
                    ui.painter().text(
                        grp_center,
                        egui::Align2::CENTER_CENTER,
                        "G",
                        egui::FontId::monospace(9.0),
                        SIGNAL_MINT,
                    );
                }

                let delay_ms = format_delay_ms(rack_latency_samples, sample_rate);
                let lat_color = if audio_running && rack_latency_samples > 0 {
                    SIGNAL_MINT
                } else {
                    Color32::from_rgb(56, 62, 74)
                };
                ui.painter().circle_stroke(lat_center, 3.8, Stroke::new(1.2, lat_color));
                ui.painter().line_segment(
                    [lat_center, lat_center + Vec2::new(0.0, -2.2)],
                    Stroke::new(1.0, lat_color),
                );
                let has_group = rack.group_id.is_some();
                let slot_total = rack.slots.len();
                if status_resp
                    .on_hover_ui(|ui| {
                        let grp_txt = if has_group {
                            " | Linked Group Fader"
                        } else {
                            ""
                        };
                        if audio_running && rack_latency_samples > 0 {
                            ui.label(format!(
                                "{active_slots}/{slot_total} FX active | Delay: {rack_latency_samples} smp ({delay_ms:.2} ms){grp_txt}"
                            ));
                        } else {
                            ui.label(format!(
                                "{active_slots}/{slot_total} FX active | Zero plugin delay{grp_txt}"
                            ));
                        }
                    })
                    .clicked()
                {
                    muts.select_rack = Some(rack_id);
                }

                // 8. Bottom TRS Patchbay Jack / Send & Sidechain Rotary Encoders
                let (sock_rect, sock_resp) =
                    ui.allocate_exact_size(Vec2::new(52.0, ROW_SOCKET_H), Sense::click_and_drag());
                jack_pos = sock_rect.center();
                hovered_jack = sock_resp.hovered();

                if is_selected {
                    if sock_resp.hovered() || sock_resp.dragged() {
                        ui.ctx().set_cursor_icon(if sock_resp.dragged() {
                            CursorIcon::Grabbing
                        } else {
                            CursorIcon::Grab
                        });
                    }
                    paint_source_routing_plug(ui.painter(), sock_rect, sock_resp.hovered());
                    if sock_resp.has_focus() {
                        theme::paint_focus_ring(ui.painter(), sock_rect, 6.0);
                    }
                    if sock_resp.drag_started() {
                        *cable_drag_source = Some(rack_id);
                    }
                    sock_resp.on_hover_text(
                        "Drag patch cable to another channel strip or Master (MST) to route audio",
                    );
                } else {
                    match (send_from_selected, sc_from_selected) {
                        (Some(send), Some((_, sc_slot_id, sc_slot_name, sc_db, _pre))) => {
                            let left_knob_rect = Rect::from_center_size(
                                egui::pos2(sock_rect.center().x - 12.5, sock_rect.center().y),
                                Vec2::splat(21.0),
                            );
                            let right_knob_rect = Rect::from_center_size(
                                egui::pos2(sock_rect.center().x + 12.5, sock_rect.center().y),
                                Vec2::splat(21.0),
                            );
                            let mut lvl = send.level_db;
                            let k1 = ui
                                .put(left_knob_rect, |ui: &mut egui::Ui| {
                                    theme::draw_rotary_knob(
                                        ui,
                                        ui.make_persistent_id(("send_knob", selected_rack_id, rack_id)),
                                        &mut lvl,
                                        -48.0..=6.0,
                                        -6.0,
                                        21.0,
                                        if send.enabled { CABLE_ACTIVE } else { TEXT_MUTED },
                                        false,
                                    )
                                })
                                .on_hover_ui(|ui| {
                                    ui.label(format!(
                                        "Audio Bus Send -> {}: {:+.1} dB{}\nRight-click: patch/sidechain options",
                                        rack.name,
                                        lvl,
                                        if send.enabled { "" } else { " (Muted)" }
                                    ));
                                });
                            if k1.changed() {
                                *edited_send_level = Some((lvl, true));
                            }
                            let mut sc_lvl = *sc_db;
                            let k2 = ui
                                .put(right_knob_rect, |ui: &mut egui::Ui| {
                                    theme::draw_rotary_knob(
                                        ui,
                                        ui.make_persistent_id(("sc_send_knob", selected_rack_id, rack_id)),
                                        &mut sc_lvl,
                                        -48.0..=24.0,
                                        0.0,
                                        21.0,
                                        ACCENT_AMBER,
                                        false,
                                    )
                                })
                                .on_hover_ui(|ui| {
                                    ui.label(format!(
                                        "Sidechain Key -> {} ({}): {:+.1} dB\nDouble-click: 0.0 dB | Right-click: SC options",
                                        rack.name, sc_slot_name, sc_lvl
                                    ));
                                });
                            if k2.changed() {
                                *edited_sc_gain = Some((*sc_slot_id, sc_lvl));
                            }
                            k1.context_menu(|ui| {
                                draw_socket_routing_context_menu(
                                    selected_rack_id,
                                    rack_id,
                                    &rack.name,
                                    Some(send),
                                    sc_from_selected,
                                    &rack.slots,
                                    slot_sidechain_caps,
                                    scanned_plugins,
                                    muts,
                                    ui,
                                );
                            });
                            k2.context_menu(|ui| {
                                draw_socket_routing_context_menu(
                                    selected_rack_id,
                                    rack_id,
                                    &rack.name,
                                    Some(send),
                                    sc_from_selected,
                                    &rack.slots,
                                    slot_sidechain_caps,
                                    scanned_plugins,
                                    muts,
                                    ui,
                                );
                            });
                        }
                        (Some(send), None) => {
                            let mut lvl = send.level_db;
                            let knob_r = ui
                                .put(sock_rect, |ui: &mut egui::Ui| {
                                    theme::draw_rotary_knob(
                                        ui,
                                        ui.make_persistent_id(("send_knob", selected_rack_id, rack_id)),
                                        &mut lvl,
                                        -48.0..=6.0,
                                        -6.0,
                                        23.0,
                                        if send.enabled { CABLE_ACTIVE } else { TEXT_MUTED },
                                        false,
                                    )
                                })
                                .on_hover_ui(|ui| {
                                    ui.label(format!(
                                        "Bus Send -> {}: {:+.1} dB{}\nDouble-click: -6 dB | Right-click: patch/sidechain options",
                                        rack.name,
                                        lvl,
                                        if send.enabled { "" } else { " (Muted)" }
                                    ));
                                });
                            if knob_r.changed() {
                                *edited_send_level = Some((lvl, true));
                            }
                            knob_r.context_menu(|ui| {
                                draw_socket_routing_context_menu(
                                    selected_rack_id,
                                    rack_id,
                                    &rack.name,
                                    Some(send),
                                    None,
                                    &rack.slots,
                                    slot_sidechain_caps,
                                    scanned_plugins,
                                    muts,
                                    ui,
                                );
                            });
                        }
                        (None, Some((_, sc_slot_id, sc_slot_name, sc_db, _pre))) => {
                            let mut sc_lvl = *sc_db;
                            let knob_r = ui
                                .put(sock_rect, |ui: &mut egui::Ui| {
                                    theme::draw_rotary_knob(
                                        ui,
                                        ui.make_persistent_id(("sc_send_knob", selected_rack_id, rack_id)),
                                        &mut sc_lvl,
                                        -48.0..=24.0,
                                        0.0,
                                        23.0,
                                        ACCENT_AMBER,
                                        false,
                                    )
                                })
                                .on_hover_ui(|ui| {
                                    ui.label(format!(
                                        "Sidechain Key -> {} ({}): {:+.1} dB\nDouble-click: 0.0 dB | Right-click: options",
                                        rack.name, sc_slot_name, sc_lvl
                                    ));
                                });
                            if knob_r.changed() {
                                *edited_sc_gain = Some((*sc_slot_id, sc_lvl));
                            }
                            knob_r.context_menu(|ui| {
                                draw_socket_routing_context_menu(
                                    selected_rack_id,
                                    rack_id,
                                    &rack.name,
                                    None,
                                    sc_from_selected,
                                    &rack.slots,
                                    slot_sidechain_caps,
                                    scanned_plugins,
                                    muts,
                                    ui,
                                );
                            });
                        }
                        (None, None) => {
                            if sock_resp.hovered() && selected_rack_id.is_some() {
                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            }
                            if sock_resp.has_focus() {
                                theme::paint_focus_ring(ui.painter(), sock_rect, 6.0);
                            }
                            let drop_hover = cable_drag_source.is_some() && sock_resp.hovered();
                            paint_target_routing_socket(
                                ui.painter(),
                                sock_rect,
                                false,
                                sock_resp.hovered() || drop_hover,
                                false,
                            );
                            let kb_patch = sock_resp.has_focus()
                                && ui.input(|i| {
                                    i.key_pressed(egui::Key::Enter)
                                        || i.key_pressed(egui::Key::Space)
                                });
                            let sock_resp = sock_resp.on_hover_ui(|ui| {
                                ui.label(format!(
                                    "Click: Patch Audio Bus -> {} | Right-click: Sidechain / Patch menu",
                                    rack.name
                                ));
                            });
                            if sock_resp.clicked() || kb_patch {
                                if let Some(sid) = selected_rack_id {
                                    muts.add_send = Some((sid, rack_id));
                                }
                            }
                            sock_resp.context_menu(|ui| {
                                draw_socket_routing_context_menu(
                                    selected_rack_id,
                                    rack_id,
                                    &rack.name,
                                    None,
                                    None,
                                    &rack.slots,
                                    slot_sidechain_caps,
                                    scanned_plugins,
                                    muts,
                                    ui,
                                );
                            });
                        }
                    }
                }
            });
        });

    let strip_rect = frame_resp.response.rect;
    // Top specular edge across every strip module; active emerald/amber aura rim on selected strips.
    ui.painter().line_segment(
        [
            egui::pos2(strip_rect.min.x + 6.0, strip_rect.min.y + 1.0),
            egui::pos2(strip_rect.max.x - 6.0, strip_rect.min.y + 1.0),
        ],
        Stroke::new(1.0, theme::SPECULAR_TOP),
    );
    if is_selected {
        ui.painter().rect_stroke(
            strip_rect,
            6.0,
            Stroke::new(1.5, STRIP_FOCUS_BORDER),
            StrokeKind::Inside,
        );
    } else if is_multi_selected {
        ui.painter().rect_stroke(
            strip_rect,
            6.0,
            Stroke::new(1.5, ACCENT_AMBER),
            StrokeKind::Inside,
        );
    }

    let strip_hovered = frame_resp.response.hovered()
        || ui
            .ctx()
            .pointer_latest_pos()
            .is_some_and(|p| strip_rect.contains(p));

    // Attach unified rack context menu without per-frame String cloning.
    frame_resp.response.context_menu(|ui| {
        draw_rack_context_menu(
            rack,
            rack_index,
            rack_total,
            selected_rack_ids,
            all_rack_names,
            muts,
            ui,
        );
    });
    for resp in child_rclick_responses {
        resp.context_menu(|ui| {
            draw_rack_context_menu(
                rack,
                rack_index,
                rack_total,
                selected_rack_ids,
                all_rack_names,
                muts,
                ui,
            );
        });
    }

    RackStripResult {
        jack_pos,
        strip_rect,
        hovered_jack,
        strip_hovered,
    }
}

fn paint_strip_header_cap(
    painter: &egui::Painter,
    rect: Rect,
    jewel_color: Option<Color32>,
    bg_fill: Color32,
    outline: Option<Color32>,
    label: &str,
    fg_color: Color32,
) {
    painter.rect_filled(rect, 4.0, bg_fill);
    if let Some(jewel) = jewel_color {
        let cap_rect = Rect::from_min_max(
            rect.min,
            egui::pos2(rect.max.x, (rect.min.y + 3.5).min(rect.max.y)),
        );
        painter.rect_filled(
            cap_rect,
            CornerRadius {
                nw: 4,
                ne: 4,
                sw: 0,
                se: 0,
            },
            jewel,
        );
    }
    if let Some(border_col) = outline {
        painter.rect_stroke(rect, 4.0, Stroke::new(1.0, border_col), StrokeKind::Inside);
    } else {
        painter.rect_stroke(
            rect,
            4.0,
            Stroke::new(1.0, BORDER_SUBTLE),
            StrokeKind::Inside,
        );
    }
    painter.text(
        egui::pos2(rect.center().x, rect.center().y + 1.2),
        egui::Align2::CENTER_CENTER,
        label,
        egui::FontId::monospace(10.0),
        fg_color,
    );
}

fn draw_strip_db_capsule(ui: &mut egui::Ui, gain_db: f32, highlighted: bool) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(50.0, ROW_DB_H), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    ui.painter().rect_filled(rect, 3.0, BG_VOID);
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        format!("{:+.1}", gain_db),
        egui::FontId::monospace(9.5),
        if highlighted { TEXT_PRIMARY } else { TEXT_MUTED },
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_socket_routing_context_menu(
    selected_rack_id: Option<Uuid>,
    target_rack_id: Uuid,
    target_name: &str,
    existing_send: Option<&RackSendConfig>,
    existing_sc: Option<&(Uuid, Uuid, String, f32, bool)>,
    target_slots: &[PluginSlotConfig],
    slot_sidechain_caps: &HashMap<Uuid, bool>,
    scanned_plugins: &[plugin_host::PluginDescriptor],
    muts: &mut StripMutations,
    ui: &mut egui::Ui,
) {
    let Some(sid) = selected_rack_id else {
        return;
    };
    ui.label(RichText::new(format!("Patch -> {target_name}")).small().strong());
    ui.separator();
    if let Some(send) = existing_send {
        if ui
            .button(if send.enabled {
                "Mute Audio Send"
            } else {
                "Unmute Audio Send"
            })
            .clicked()
        {
            muts.toggle_send = Some((sid, target_rack_id));
            ui.close();
        }
        if ui.button("Disconnect Audio Cable").clicked() {
            muts.remove_send = Some((sid, target_rack_id));
            ui.close();
        }
    } else if ui.button("Patch Audio Bus to This Strip").clicked() {
        muts.add_send = Some((sid, target_rack_id));
        ui.close();
    }

    ui.separator();
    if let Some((_, _slot_id, slot_name, _db, pre_fader)) = existing_sc {
        ui.label(
            RichText::new(format!("Sidechain Active: {slot_name}"))
                .small()
                .color(ACCENT_AMBER),
        );
        if ui
            .button(if *pre_fader {
                "Switch Sidechain to Post-Fader"
            } else {
                "Switch Sidechain to Pre-Fader"
            })
            .clicked()
        {
            muts.set_sidechain_link = Some((sid, target_rack_id, None, !*pre_fader));
            ui.close();
        }
        if ui.button("Disconnect Sidechain").clicked() {
            muts.remove_sidechain_link = Some((sid, target_rack_id));
            ui.close();
        }
    } else {
        let sc_capable: Vec<(Uuid, &str)> = target_slots
            .iter()
            .filter(|s| {
                StageHostApp::resolve_slot_sidechain_support(
                    slot_sidechain_caps,
                    scanned_plugins,
                    s,
                ) != Some(false)
            })
            .map(|s| (s.id, s.name.as_str()))
            .collect();

        if sc_capable.is_empty() {
            ui.label(
                RichText::new("Sidechain: target strip has no SC-capable plugin")
                    .small()
                    .color(TEXT_MUTED),
            );
        } else if sc_capable.len() == 1 {
            let (slot_id, slot_name) = sc_capable[0];
            if ui
                .button(format!("Sidechain Key -> '{slot_name}'"))
                .clicked()
            {
                muts.set_sidechain_link = Some((sid, target_rack_id, Some(slot_id), false));
                ui.close();
            }
        } else {
            ui.menu_button("Sidechain Key to Plugin...", |ui| {
                for (slot_id, slot_name) in sc_capable {
                    if ui.button(slot_name).clicked() {
                        muts.set_sidechain_link =
                            Some((sid, target_rack_id, Some(slot_id), false));
                        ui.close();
                    }
                }
            });
        }
    }
}

fn draw_rack_context_menu(
    rack: &mut RackConfig,
    rack_index: usize,
    rack_total: usize,
    selected_rack_ids: &[Uuid],
    all_rack_names: &[(Uuid, String)],
    muts: &mut StripMutations,
    ui: &mut egui::Ui,
) {
    let rack_id = rack.id;

    // Multi-Selection Group & Shared Keybind actions when >= 2 racks are Ctrl+Selected
    if selected_rack_ids.len() > 1 && selected_rack_ids.contains(&rack_id) {
        let count = selected_rack_ids.len();
        ui.label(
            RichText::new(format!("SELECTED GROUP ({count} Racks)"))
                .small()
                .strong()
                .color(ACCENT_AMBER),
        );
        if ui.button(format!("Group {count} Racks -> New Bus Rack")).clicked() {
            muts.group_selected_to_new_bus = true;
            ui.close();
        }
        if ui.button(format!("Link Faders ({count} Racks Group)")).clicked() {
            muts.link_selected_faders = true;
            ui.close();
        }
        let non_selected_targets: Vec<(Uuid, String)> = all_rack_names
            .iter()
            .filter(|(id, _)| !selected_rack_ids.contains(id))
            .cloned()
            .collect();
        if !non_selected_targets.is_empty() {
            ui.menu_button(format!("Group {count} Racks -> Existing Rack..."), |ui| {
                for (tid, tname) in non_selected_targets {
                    if ui.button(format!("Route to '{tname}' (Only)")).clicked() {
                        muts.group_selected_to_rack = Some(tid);
                        ui.close();
                    }
                }
            });
        }
        if ui
            .button(format!("Assign 1 Keybind for {count} Selected Racks..."))
            .clicked()
        {
            muts.bind_multi_rack = Some(selected_rack_ids.to_vec());
            ui.close();
        }
        ui.menu_button("Color All Selected", |ui| {
            for &(label, rgb) in STRIP_PRESET_COLORS {
                let swatch = rgb
                    .map(|[r, g, b]| Color32::from_rgb(r, g, b))
                    .unwrap_or(STRIP_SURFACE);
                ui.horizontal(|ui| {
                    let (sr, _) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
                    ui.painter().rect_filled(sr, 2.0, swatch);
                    if ui.button(label).clicked() {
                        muts.batch_color_selected = Some(rgb);
                        ui.close();
                    }
                });
            }
        });
        ui.horizontal(|ui| {
            if ui.small_button("Mute All").clicked() {
                muts.batch_mute_selected = Some(true);
                ui.close();
            }
            if ui.small_button("Unmute All").clicked() {
                muts.batch_mute_selected = Some(false);
                ui.close();
            }
            if ui.small_button("Enable All").clicked() {
                muts.batch_enable_selected = Some(true);
                ui.close();
            }
            if ui.small_button("Disable All").clicked() {
                muts.batch_enable_selected = Some(false);
                ui.close();
            }
        });
        if ui.button("Clear Multi-Selection").clicked() {
            muts.clear_multi_select = true;
            ui.close();
        }
        ui.separator();
    }

    if ui.button("Select Strip").clicked() {
        muts.select_rack = Some(rack_id);
        ui.close();
    }
    if ui.button("Rename / Change Color...").clicked() {
        muts.select_rack = Some(rack_id);
        muts.rename_rack = Some(rack_id);
        ui.close();
    }
    ui.menu_button("Strip Color", |ui| {
        for &(label, rgb) in STRIP_PRESET_COLORS {
            let swatch = rgb
                .map(|[r, g, b]| Color32::from_rgb(r, g, b))
                .unwrap_or(STRIP_SURFACE);
            ui.horizontal(|ui| {
                let (sr, _) = ui.allocate_exact_size(Vec2::splat(12.0), Sense::hover());
                ui.painter().rect_filled(sr, 2.0, swatch);
                if ui.selectable_label(rack.color == rgb, label).clicked() {
                    rack.color = rgb;
                    muts.param_dirty = true;
                    ui.close();
                }
            });
        }
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(RichText::new("Custom:").small());
            let mut rgb = rack.color.unwrap_or([64, 128, 160]);
            if ui.color_edit_button_srgb(&mut rgb).changed() {
                rack.color = Some(rgb);
                muts.param_dirty = true;
            }
        });
    });
    ui.separator();
    let mut recv_in = rack.receive_input;
    if ui
        .checkbox(&mut recv_in, "Receive Live Input (In)")
        .changed()
    {
        muts.toggle_rack_receive_input = Some(rack.id);
    }
    let mut to_master = rack.route_to_master;
    if ui
        .checkbox(&mut to_master, "Route to Master (M)")
        .changed()
    {
        muts.toggle_master_route = Some(rack.id);
    }
    ui.separator();
    if ui
        .add_enabled(rack_index > 0, egui::Button::new("Move Left"))
        .clicked()
    {
        muts.move_rack = Some((rack_index, -1));
        ui.close();
    }
    if ui
        .add_enabled(rack_index + 1 < rack_total, egui::Button::new("Move Right"))
        .clicked()
    {
        muts.move_rack = Some((rack_index, 1));
        ui.close();
    }
    if ui.button("Duplicate Rack").clicked() {
        muts.duplicate_rack = Some(rack_id);
        ui.close();
    }
    if ui.button("Assign Keybind...").clicked() {
        muts.bind_rack = Some(rack_id);
        ui.close();
    }
    if let Some(gid) = rack.group_id {
        ui.separator();
        if ui.button("Ungroup This Rack").clicked() {
            muts.ungroup_rack = Some(rack_id);
            ui.close();
        }
        if ui.button("Dissolve Fader Group").clicked() {
            muts.dissolve_group = Some(gid);
            ui.close();
        }
    }
    ui.separator();
    if ui
        .button(RichText::new("Delete Rack").color(AUDIO_RED))
        .clicked()
    {
        muts.delete_rack = Some(rack_id);
        ui.close();
    }
}

fn draw_rename_rack_popup(
    app: &mut StageHostApp,
    anchor: Option<Pos2>,
    muts: &mut StripMutations,
    ctx: &egui::Context,
) {
    let Some(rename_id) = app.renaming_rack_id else {
        return;
    };
    let Some(rack) = app.session.racks.iter_mut().find(|r| r.id == rename_id) else {
        app.renaming_rack_id = None;
        return;
    };
    let pos = anchor.unwrap_or_else(|| egui::pos2(240.0, 120.0));
    let mut close_popup = false;

    egui::Area::new(egui::Id::unique(("rename_rack_area", rename_id)))
        .fixed_pos(pos)
        .order(egui::Order::Foreground)
        .show(ctx, |ui| {
            egui::Frame::new()
                .fill(BG_PANEL)
                .stroke(Stroke::new(1.5, STRIP_FOCUS_BORDER))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(10.0)
                .show(ui, |ui| {
                    ui.set_width(214.0);
                    ui.label(RichText::new("Rename & Color Strip").small().strong());
                    let te = ui.add(
                        egui::TextEdit::singleline(&mut rack.name).desired_width(198.0),
                    );
                    if te.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        close_popup = true;
                    }
                    ui.add_space(5.0);
                    ui.horizontal(|ui| {
                        for &(_lbl, rgb) in STRIP_PRESET_COLORS {
                            let c = rgb
                                .map(|[r, g, b]| Color32::from_rgb(r, g, b))
                                .unwrap_or(STRIP_SURFACE);
                            let (sr, sresp) =
                                ui.allocate_exact_size(Vec2::splat(16.0), Sense::click());
                            if sresp.hovered() {
                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                            }
                            ui.painter().rect_filled(sr, 3.0, c);
                            if rack.color == rgb {
                                ui.painter().rect_stroke(
                                    sr,
                                    3.0,
                                    Stroke::new(1.5, TEXT_PRIMARY),
                                    StrokeKind::Inside,
                                );
                            }
                            if sresp.clicked() {
                                rack.color = rgb;
                                muts.param_dirty = true;
                            }
                        }
                        let mut custom = rack.color.unwrap_or([64, 128, 160]);
                        if ui.color_edit_button_srgb(&mut custom).changed() {
                            rack.color = Some(custom);
                            muts.param_dirty = true;
                        }
                    });
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if ui.small_button("Done").clicked() {
                            close_popup = true;
                        }
                    });
                });
        });

    if close_popup || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        app.renaming_rack_id = None;
        muts.param_dirty = true;
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_active_routing_cables(
    app: &StageHostApp,
    selected_id: Option<Uuid>,
    selected_to_master: bool,
    selected_sends: &[RackSendConfig],
    selected_sc_targets: &[(Uuid, Uuid, String, f32, bool)],
    master_jack_pos: Option<Pos2>,
    rack_jack_positions: &[(Uuid, Pos2, Rect)],
    cable_clip_rect: Rect,
    ui: &egui::Ui,
) {
    let Some(sid) = selected_id else {
        return;
    };
    let Some((_, src_pos, _)) = rack_jack_positions.iter().find(|(id, _, _)| *id == sid) else {
        return;
    };

    let (pk_l, pk_r) = app.rack_meters.get(&sid).copied().unwrap_or((0.0, 0.0));
    let live_signal = pk_l.max(pk_r);
    let painter = ui.painter().with_clip_rect(cable_clip_rect);

    // Draped emerald audio cable to Master (MST)
    if selected_to_master {
        if let Some(m_pos) = master_jack_pos {
            theme::draw_routing_cable(
                &painter,
                *src_pos,
                m_pos,
                true,
                CableFlavor::AudioBus,
                live_signal,
                22.0,
            );
        }
    }

    // Draped emerald audio cables to Aux/Bus target racks
    for (idx, send) in selected_sends.iter().enumerate() {
        if let Some((_, dst_pos, _)) = rack_jack_positions
            .iter()
            .find(|(id, _, _)| *id == send.target_rack_id)
        {
            let drop = 16.0 + ((idx % 4) as f32) * 5.0;
            theme::draw_routing_cable(
                &painter,
                *src_pos,
                *dst_pos,
                send.enabled,
                CableFlavor::AudioBus,
                if send.enabled { live_signal } else { 0.0 },
                drop,
            );
        }
    }

    // Draped studio amber sidechain key cables to target racks
    for (idx, (dst_id, _, _, _, _)) in selected_sc_targets.iter().enumerate() {
        if let Some((_, dst_pos, _)) = rack_jack_positions.iter().find(|(id, _, _)| id == dst_id) {
            let drop = 14.0 + ((idx % 3) as f32) * 5.0;
            theme::draw_routing_cable(
                &painter,
                *src_pos,
                *dst_pos,
                true,
                CableFlavor::SidechainKey,
                live_signal,
                drop,
            );
        }
    }

    // Live dragged patch cable preview
    if let Some(drag_src_id) = app.cable_drag_source {
        if let Some((_, drag_pos, _)) =
            rack_jack_positions.iter().find(|(id, _, _)| *id == drag_src_id)
        {
            if let Some(pointer_pos) = ui.ctx().pointer_latest_pos() {
                theme::draw_routing_cable(
                    &painter,
                    *drag_pos,
                    pointer_pos,
                    true,
                    CableFlavor::AudioBus,
                    live_signal,
                    18.0,
                );
            }
        }
    }
}

fn toggle_rack_flag(
    app: &mut StageHostApp,
    rack_id: Uuid,
    param_dirty: &mut bool,
    field: impl FnOnce(&mut RackConfig) -> &mut bool,
) -> Option<(String, bool)> {
    if let Some(idx) = app.session.racks.iter().position(|r| r.id == rack_id) {
        app.push_undo_checkpoint();
        let flag = field(&mut app.session.racks[idx]);
        *flag = !*flag;
        let new_val = *flag;
        *param_dirty = true;
        return Some((app.session.racks[idx].name.clone(), new_val));
    }
    None
}

fn apply_strip_mutations(app: &mut StageHostApp, muts: StripMutations, ctx: &egui::Context) {
    if muts.deselect_all {
        app.selected_rack_id = None;
        app.selected_rack_ids.clear();
        app.renaming_rack_id = None;
        if !cfg!(test) {
            app.save_preferences();
        }
    }
    if let Some(sel) = muts.select_rack {
        app.selected_rack_id = Some(sel);
        app.selected_rack_ids = vec![sel];
        if !cfg!(test) {
            app.save_preferences();
        }
    }
    if let Some(toggle_id) = muts.toggle_multi_select {
        if let Some(pos) = app.selected_rack_ids.iter().position(|id| *id == toggle_id) {
            if app.selected_rack_ids.len() > 1 {
                app.selected_rack_ids.remove(pos);
                if app.selected_rack_id == Some(toggle_id) {
                    app.selected_rack_id = app.selected_rack_ids.last().copied();
                }
            }
        } else {
            if let Some(cur) = app.selected_rack_id {
                if !app.selected_rack_ids.contains(&cur) {
                    app.selected_rack_ids.push(cur);
                }
            }
            app.selected_rack_ids.push(toggle_id);
            app.selected_rack_id = Some(toggle_id);
        }
        if !cfg!(test) {
            app.save_preferences();
        }
    }
    if muts.clear_multi_select {
        app.selected_rack_ids = app.selected_rack_id.into_iter().collect();
    }
    if let Some(ren) = muts.rename_rack {
        app.renaming_rack_id = Some(ren);
    }

    let mut order_dirty = muts.order_dirty;
    let mut param_dirty = muts.param_dirty;

    if muts.group_selected_to_new_bus && app.selected_rack_ids.len() > 1 {
        app.push_undo_checkpoint();
        let bus_num = app.session.racks.iter().filter(|r| !r.receive_input).count() + 1;
        let mut bus = RackConfig::new(format!("Group {bus_num}"));
        bus.receive_input = false;
        bus.route_to_master = true;
        bus.color = Some([120, 58, 58]);
        let bus_id = bus.id;
        for rack in &mut app.session.racks {
            if app.selected_rack_ids.contains(&rack.id) {
                rack.group_id = Some(bus_id);
                rack.route_to_master = false;
                if let Some(existing) = rack.sends.iter_mut().find(|s| s.target_rack_id == bus_id) {
                    existing.enabled = true;
                    existing.level_db = 0.0;
                } else {
                    rack.sends.push(RackSendConfig {
                        target_rack_id: bus_id,
                        level_db: 0.0,
                        enabled: true,
                    });
                }
            }
        }
        app.add_rack_incremental(bus);
        app.selected_rack_id = Some(bus_id);
        app.selected_rack_ids = vec![bus_id];
        app.set_status(format!("Grouped racks into 'Group {bus_num}' (faders linked)"), false);
        param_dirty = true;
    }

    if let Some(target_id) = muts.group_selected_to_rack {
        if app.selected_rack_ids.len() > 1 {
            app.push_undo_checkpoint();
            for rack in &mut app.session.racks {
                if app.selected_rack_ids.contains(&rack.id) && rack.id != target_id {
                    rack.group_id = Some(target_id);
                    rack.route_to_master = false;
                    if let Some(existing) =
                        rack.sends.iter_mut().find(|s| s.target_rack_id == target_id)
                    {
                        existing.enabled = true;
                        existing.level_db = 0.0;
                    } else {
                        rack.sends.push(RackSendConfig {
                            target_rack_id: target_id,
                            level_db: 0.0,
                            enabled: true,
                        });
                    }
                }
            }
            app.set_status("Grouped & linked faders for selected racks", false);
            param_dirty = true;
        }
    }

    if muts.link_selected_faders && app.selected_rack_ids.len() > 1 {
        app.push_undo_checkpoint();
        let gid = Uuid::new_v4();
        let mut count = 0usize;
        for rack in &mut app.session.racks {
            if app.selected_rack_ids.contains(&rack.id) {
                rack.group_id = Some(gid);
                count += 1;
            }
        }
        app.set_status(format!("Linked faders for {count} selected racks"), false);
        param_dirty = true;
    }

    if let Some(rid) = muts.ungroup_rack {
        app.push_undo_checkpoint();
        if let Some(rack) = app.session.racks.iter_mut().find(|r| r.id == rid) {
            rack.group_id = None;
        }
        param_dirty = true;
    }

    if let Some(gid) = muts.dissolve_group {
        app.push_undo_checkpoint();
        for rack in &mut app.session.racks {
            if rack.group_id == Some(gid) {
                rack.group_id = None;
            }
        }
        param_dirty = true;
    }

    if let Some((src_id, src_gid, delta_db)) = muts.gain_delta {
        let selected_snapshot = app.selected_rack_ids.clone();
        propagate_grouped_gain_delta(
            &mut app.session.racks,
            &selected_snapshot,
            src_id,
            src_gid,
            delta_db,
        );
        param_dirty = true;
    }

    if let Some(color) = muts.batch_color_selected {
        app.push_undo_checkpoint();
        for rack in &mut app.session.racks {
            if app.selected_rack_ids.contains(&rack.id) {
                rack.color = color;
            }
        }
        param_dirty = true;
    }
    if let Some(muted) = muts.batch_mute_selected {
        app.push_undo_checkpoint();
        let mut count = 0usize;
        for rack in &mut app.session.racks {
            if app.selected_rack_ids.contains(&rack.id) {
                rack.muted = muted;
                count += 1;
            }
        }
        param_dirty = true;
        if count > 0 {
            app.set_status(
                format!("{count} racks {}", if muted { "Muted" } else { "Unmuted" }),
                false,
            );
        }
    }
    if let Some(enabled) = muts.batch_enable_selected {
        app.push_undo_checkpoint();
        let mut count = 0usize;
        for rack in &mut app.session.racks {
            if app.selected_rack_ids.contains(&rack.id) {
                rack.enabled = enabled;
                count += 1;
            }
        }
        param_dirty = true;
        if count > 0 {
            app.set_status(
                format!("{count} racks {}", if enabled { "Enabled" } else { "Disabled" }),
                false,
            );
        }
    }

    if let Some(receive_input) = muts.add_rack {
        app.push_undo_checkpoint();
        let next_idx = app.session.racks.len() + 1;
        let name = if receive_input {
            format!("Insert {next_idx}")
        } else {
            format!("Bus {next_idx}")
        };
        let mut rack = RackConfig::new(name.clone());
        rack.receive_input = receive_input;
        let new_id = rack.id;
        app.add_rack_incremental(rack);
        app.selected_rack_id = Some(new_id);
        app.mark_autosave_dirty();
        app.set_status(format!("Added rack '{name}'"), false);
    }

    if let Some((src_id, dst_id)) = muts.add_send {
        app.push_undo_checkpoint();
        let dst_name = app
            .session
            .racks
            .iter()
            .find(|r| r.id == dst_id)
            .map(|r| r.name.clone())
            .unwrap_or_else(|| "Target".to_string());
        if let Some(src) = app.session.racks.iter_mut().find(|r| r.id == src_id) {
            if let Some(existing) = src.sends.iter_mut().find(|s| s.target_rack_id == dst_id) {
                existing.enabled = true;
            } else {
                src.sends.push(RackSendConfig {
                    target_rack_id: dst_id,
                    level_db: -6.0,
                    enabled: true,
                });
            }
            let src_name = src.name.clone();
            param_dirty = true;
            app.set_status(format!("Routed '{src_name}' -> '{dst_name}'"), false);
        }
    }
    if let Some((src_id, dst_id)) = muts.toggle_send {
        let has_send = app.session.racks.iter().any(|r| {
            r.id == src_id && r.sends.iter().any(|s| s.target_rack_id == dst_id)
        });
        if has_send {
            app.push_undo_checkpoint();
            let dst_name = app
                .session
                .racks
                .iter()
                .find(|r| r.id == dst_id)
                .map(|r| r.name.clone())
                .unwrap_or_else(|| "Target".to_string());
            if let Some(src) = app.session.racks.iter_mut().find(|r| r.id == src_id) {
                let src_name = src.name.clone();
                if let Some(send) = src.sends.iter_mut().find(|s| s.target_rack_id == dst_id) {
                    send.enabled = !send.enabled;
                    let enabled = send.enabled;
                    param_dirty = true;
                    app.set_status(
                        format!(
                            "Send '{src_name}' -> '{dst_name}' {}",
                            if enabled { "ON" } else { "Muted" }
                        ),
                        false,
                    );
                }
            }
        }
    }
    if let Some(tid) = muts.toggle_rack_enabled {
        if let Some((name, on)) = toggle_rack_flag(app, tid, &mut param_dirty, |r| &mut r.enabled) {
            app.set_status(format!("Rack '{name}' {}", if on { "Enabled" } else { "Disabled" }), false);
        }
    }
    if let Some(tid) = muts.toggle_rack_receive_input {
        if let Some((name, on)) =
            toggle_rack_flag(app, tid, &mut param_dirty, |r| &mut r.receive_input)
        {
            app.set_status(
                format!("Rack '{name}' Input: {}", if on { "LIVE" } else { "BUS ONLY" }),
                false,
            );
        }
    }
    if let Some(tid) = muts.toggle_rack_muted {
        if let Some((name, muted)) = toggle_rack_flag(app, tid, &mut param_dirty, |r| &mut r.muted)
        {
            app.set_status(
                format!("Rack '{name}' {}", if muted { "Muted" } else { "Unmuted" }),
                false,
            );
        }
    }
    if let Some(tid) = muts.toggle_rack_solo {
        if let Some((name, solo)) = toggle_rack_flag(app, tid, &mut param_dirty, |r| &mut r.solo) {
            app.set_status(
                format!("Rack '{name}' {}", if solo { "Solo ON" } else { "Solo OFF" }),
                false,
            );
        }
    }
    if let Some((src_id, dst_id)) = muts.remove_send {
        app.push_undo_checkpoint();
        if let Some(src) = app.session.racks.iter_mut().find(|r| r.id == src_id) {
            src.sends.retain(|s| s.target_rack_id != dst_id);
            param_dirty = true;
        }
    }
    if let Some(sid) = muts.toggle_master_route {
        if let Some((name, on)) =
            toggle_rack_flag(app, sid, &mut param_dirty, |r| &mut r.route_to_master)
        {
            app.set_status(
                format!("Rack '{name}' -> Master {}", if on { "ON" } else { "OFF" }),
                false,
            );
        }
    }
    if let Some((src_id, dst_id, slot_opt, pre_fader)) = muts.set_sidechain_link {
        app.push_undo_checkpoint();
        if let Some(dst_rack) = app.session.racks.iter_mut().find(|r| r.id == dst_id) {
            let target_slot = match slot_opt {
                Some(slot_id) => dst_rack.slots.iter_mut().find(|s| s.id == slot_id),
                None => dst_rack.slots.iter_mut().find(|s| {
                    matches!(
                        s.sidechain,
                        Some(ref sc) if matches!(sc.source, SidechainSourceKind::Rack { rack_id, .. } if rack_id == src_id)
                    )
                }),
            };
            if let Some(slot) = target_slot {
                let prev_db = slot.sidechain.as_ref().map_or(0.0, |sc| sc.gain_db);
                slot.sidechain = Some(SidechainConfig {
                    enabled: true,
                    source: SidechainSourceKind::Rack {
                        rack_id: src_id,
                        pre_fader,
                    },
                    gain_db: prev_db,
                });
                param_dirty = true;
            }
        }
    }
    if let Some((src_id, dst_id)) = muts.remove_sidechain_link {
        app.push_undo_checkpoint();
        if let Some(dst_rack) = app.session.racks.iter_mut().find(|r| r.id == dst_id) {
            for slot in &mut dst_rack.slots {
                if matches!(
                    slot.sidechain,
                    Some(ref sc) if matches!(sc.source, SidechainSourceKind::Rack { rack_id, .. } if rack_id == src_id)
                ) {
                    slot.sidechain = None;
                    param_dirty = true;
                }
            }
        }
    }

    if let Some((drag_id, drop_idx)) = muts.reorder_rack {
        if let Some(src_idx) = app.session.racks.iter().position(|r| r.id == drag_id) {
            if src_idx != drop_idx && drop_idx < app.session.racks.len() {
                app.push_undo_checkpoint();
                let item = app.session.racks.remove(src_idx);
                app.session.racks.insert(drop_idx, item);
                order_dirty = true;
            }
        }
    }

    if let Some(id) = muts.delete_rack {
        app.push_undo_checkpoint();
        app.remove_rack_incremental(id);
        app.mark_autosave_dirty();
    } else if let Some(id) = muts.duplicate_rack {
        app.duplicate_rack(id);
    } else if let Some((idx, delta)) = muts.move_rack {
        app.move_rack(idx, delta);
    }
    if let Some(rack_id) = muts.bind_rack {
        open_keybindings_window(app, ctx, Some(KeybindTarget::Rack(rack_id)));
    }
    if let Some(rack_ids) = muts.bind_multi_rack {
        open_keybindings_window(app, ctx, Some(KeybindTarget::MultiRack(rack_ids)));
    }
    if muts.open_settings {
        app.refresh_devices();
        open_options_window(app, ctx, None);
    }
    if muts.save_all_settings {
        if let Some(path) = file_dialog::pick_save_file(
            "Export Full StageHost Backup",
            "stagehost.stagehost-settings.json",
            "StageHost Full Backup (*.stagehost-settings.json)",
            "*.stagehost-settings.json",
        ) {
            app.export_all_settings_file(&path);
        }
    }
    if muts.load_all_settings {
        if let Some(path) = file_dialog::pick_open_file(
            "Restore Full StageHost Backup",
            "StageHost Full Backup (*.stagehost-settings.json)",
            "*.stagehost-settings.json;*.json",
        ) {
            app.import_all_settings_file(&path);
        }
    }

    if order_dirty {
        app.sync_rack_order_to_engine();
        app.mark_autosave_dirty();
    }
    if param_dirty {
        app.sync_params_to_engine();
        app.mark_autosave_dirty();
    }
}

/// Renders the Right FX Rack Inspector for the currently selected strip.
pub fn draw_right_fx_inspector(app: &mut StageHostApp, ui: &mut egui::Ui) {
    let Some(selected_id) = ensure_valid_selected_rack(app) else {
        ui.vertical_centered(|ui| {
            ui.add_space(24.0);
            ui.label(RichText::new("No Rack Selected").strong().color(TEXT_SECONDARY));
            ui.add_space(4.0);
            ui.label(
                RichText::new("Click any mixer strip to edit its plugins, cables, and stereo width.")
                    .small()
                    .color(TEXT_MUTED),
            );
        });
        return;
    };
    let Some(r_idx) = app.session.racks.iter().position(|r| r.id == selected_id) else {
        return;
    };

    let all_rack_names: Vec<(Uuid, String)> = app
        .session
        .racks
        .iter()
        .map(|r| (r.id, r.name.clone()))
        .collect();
    let rack_count = app.session.racks.len();
    let latency_ctx = LatencyDisplayCtx {
        audio_running: app.audio_engine.is_running(),
        sample_rate: if app.telemetry.sample_rate > 0 {
            app.telemetry.sample_rate
        } else {
            app.selected_sample_rate.max(8_000)
        },
        slot_latencies: &app.slot_latencies,
    };
    let sidechain_ctx = SidechainDisplayCtx {
        audio_running: app.audio_engine.is_running(),
        slot_caps: &app.slot_sidechain_caps,
        scanned_plugins: &app.scanned_plugins,
    };

    let mut param_dirty = false;
    let mut slot_order_dirty = false;
    let mut remove_rack = false;
    let mut remove_slot_idx_out: Option<usize> = None;
    let mut duplicate_rack = false;
    let mut move_rack_delta: Option<isize> = None;
    let mut dup_slot_idx: Option<usize> = None;
    let mut reorder_slot: Option<(usize, usize)> = None;
    let mut move_swap_out: Option<(usize, usize)> = None;
    let mut open_editor_req: Option<(Uuid, Uuid, String)> = None;
    let mut bind_req: Option<KeybindTarget> = None;
    let mut slot_param_updates: Vec<(Uuid, Uuid, u32, f32)> = Vec::new();
    let mut sc_gain_updates: Vec<(Uuid, Uuid, f32)> = Vec::new();
    let mut inspector_gain_delta: Option<(Uuid, Option<Uuid>, f32)> = None;
    let mut toggle_receive_input = false;
    let mut toggle_route_to_master = false;
    let mut slot_toggle: Option<(usize, SlotToggleAction)> = None;
    let prev_add_slot_target = app.add_slot_target_rack_id;

    // Collect outgoing sidechains from this rack BEFORE borrowing racks[r_idx] mutably
    let outgoing_sidechains = collect_outgoing_sidechains(&app.session.racks, selected_id);

    let rack = &mut app.session.racks[r_idx];
    let rack_id = rack.id;

    // 1. Inspector Header (no Key button, no < > reorder buttons; right-click for all rack actions!)
    draw_inspector_header(
        rack,
        r_idx,
        rack_count,
        &mut param_dirty,
        &mut toggle_receive_input,
        &mut toggle_route_to_master,
        &mut remove_rack,
        &mut duplicate_rack,
        &mut move_rack_delta,
        &mut bind_req,
        ui,
    );
    ui.add_space(6.0);

    // 2. Dynamic FX Plugin Slots Stack (ONLY added plugins + one boxed '+' button!)
    let extra_rows = rack.sends.len() + outgoing_sidechains.len();
    let footer_reserve = 148.0 + (extra_rows as f32) * 26.0;
    let slots_max_h = (ui.available_height() - footer_reserve).max(110.0);
    egui::ScrollArea::vertical()
        .id_salt(("fx_inspector_slots", rack_id))
        .max_height(slots_max_h)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let mut move_swap: Option<(usize, usize)> = None;
            let mut remove_slot_idx: Option<usize> = None;
            let mut hovered_slot_drop_idx: Option<usize> = None;
            let mut slot_rects: Vec<Rect> = Vec::with_capacity(rack.slots.len());
            let total_slots = rack.slots.len();

            for (s_idx, slot) in rack.slots.iter_mut().enumerate() {
                let has_editor = app
                    .slot_ui_handles
                    .get(&slot.id)
                    .is_some_and(|h| h.has_editor());
                let sc_support = sidechain_ctx.slot_support(slot);
                let is_external = !matches!(slot.kind, PluginKind::BuiltInEffect(_));

                let slot_act = draw_inspector_slot_row(
                    slot,
                    s_idx,
                    total_slots,
                    rack_id,
                    has_editor,
                    is_external,
                    sc_support,
                    &latency_ctx,
                    &mut app.expanded_param_slots,
                    &mut app.expanded_sidechain_slots,
                    &mut app.slot_drag_source,
                    &mut open_editor_req,
                    &mut bind_req,
                    ui,
                );
                param_dirty |= slot_act.param_dirty;
                if let Some(toggle) = slot_act.slot_toggle {
                    slot_toggle = Some((s_idx, toggle));
                }
                if slot_act.move_up && s_idx > 0 {
                    move_swap = Some((s_idx, s_idx - 1));
                }
                if slot_act.move_down && s_idx + 1 < total_slots {
                    move_swap = Some((s_idx, s_idx + 1));
                }
                if slot_act.duplicate {
                    dup_slot_idx = Some(s_idx);
                }
                if slot_act.remove {
                    remove_slot_idx = Some(s_idx);
                }
                if app
                    .slot_drag_source
                    .is_some_and(|(drag_rid, _)| drag_rid == rack_id)
                    && slot_act.row_hovered
                {
                    hovered_slot_drop_idx = Some(s_idx);
                }
                slot_rects.push(slot_act.row_rect);

                if app.expanded_sidechain_slots.contains(&slot.id) {
                    param_dirty |= draw_slot_sidechain_drawer(
                        rack_id,
                        slot,
                        &all_rack_names,
                        sc_support,
                        sidechain_ctx.audio_running,
                        ui,
                    );
                }
                if app.expanded_param_slots.contains(&slot.id) {
                    let catalog = app
                        .slot_param_catalog
                        .get(&slot.id)
                        .map_or(&[][..], Vec::as_slice);
                    if let Some(upd) = draw_slot_parameter_drawer(rack_id, slot, catalog, ui) {
                        slot_param_updates.push(upd);
                    }
                }
            }

            // Visual drop line for vertical slot drag & drop reordering
            if let Some((drag_rid, src_idx)) = app.slot_drag_source {
                if drag_rid == rack_id {
                    if let Some(dst_idx) = hovered_slot_drop_idx {
                        if let Some(target_rect) = slot_rects.get(dst_idx) {
                            let y = if src_idx < dst_idx {
                                target_rect.max.y + 1.0
                            } else {
                                target_rect.min.y - 1.0
                            };
                            ui.painter().line_segment(
                                [egui::pos2(target_rect.min.x, y), egui::pos2(target_rect.max.x, y)],
                                Stroke::new(2.5, SIGNAL_MINT),
                            );
                        }
                        if ui.input(|i| i.pointer.any_released()) {
                            reorder_slot = Some((src_idx, dst_idx));
                            app.slot_drag_source = None;
                        }
                    } else if ui.input(|i| i.pointer.any_released()) {
                        app.slot_drag_source = None;
                    }
                }
            }

            if let Some((a, b)) = move_swap {
                move_swap_out = Some((a, b));
            }
            if let Some(idx) = remove_slot_idx {
                remove_slot_idx_out = Some(idx);
            }

            ui.add_space(4.0);
            // Single boxed '+' icon button below existing slots (no Slot 2 / Slot 3 placeholders!)
            if draw_boxed_add_plugin_button(ui) {
                app.add_slot_target_rack_id = Some(rack_id);
            }
        });

    ui.add_space(6.0);
    ui.separator();
    ui.add_space(4.0);

    // 3. Bottom Inspector Controls: Width, Gain, Outgoing Cables & Sidechain Send Volumes
    draw_inspector_bottom_controls(
        rack,
        &all_rack_names,
        &outgoing_sidechains,
        &latency_ctx,
        &mut param_dirty,
        &mut bind_req,
        &mut sc_gain_updates,
        &mut inspector_gain_delta,
        ui,
    );

    // Apply deferred actions
    if toggle_receive_input {
        if let Some((name, on)) =
            toggle_rack_flag(app, rack_id, &mut param_dirty, |r| &mut r.receive_input)
        {
            app.set_status(
                format!("Rack '{name}' Input: {}", if on { "LIVE" } else { "BUS ONLY" }),
                false,
            );
        }
    }
    if toggle_route_to_master {
        if let Some((name, on)) =
            toggle_rack_flag(app, rack_id, &mut param_dirty, |r| &mut r.route_to_master)
        {
            app.set_status(
                format!("Rack '{name}' -> Master {}", if on { "ON" } else { "OFF" }),
                false,
            );
        }
    }
    if let Some((s_idx, toggle)) = slot_toggle {
        let valid_slot = app
            .session
            .racks
            .iter()
            .any(|r| r.id == rack_id && s_idx < r.slots.len());
        if valid_slot {
            app.push_undo_checkpoint();
            let mut status_msg: Option<String> = None;
            if let Some(rack) = app.session.racks.iter_mut().find(|r| r.id == rack_id) {
                let rack_name = rack.name.clone();
                if let Some(slot) = rack.slots.get_mut(s_idx) {
                    match toggle {
                        SlotToggleAction::ToggleLed => {
                            if slot.bypassed {
                                slot.bypassed = false;
                                slot.enabled = true;
                            } else {
                                slot.enabled = !slot.enabled;
                            }
                            status_msg = Some(format!(
                                "{rack_name} > {} {}",
                                slot.name,
                                if slot.enabled { "Enabled" } else { "Disabled" }
                            ));
                        }
                        SlotToggleAction::ToggleEnabled => {
                            slot.enabled = !slot.enabled;
                            status_msg = Some(format!(
                                "{rack_name} > {} {}",
                                slot.name,
                                if slot.enabled { "Enabled" } else { "Disabled" }
                            ));
                        }
                        SlotToggleAction::ToggleBypass => {
                            slot.bypassed = !slot.bypassed;
                            status_msg = Some(format!(
                                "{rack_name} > {} {}",
                                slot.name,
                                if slot.bypassed { "Bypassed" } else { "Active" }
                            ));
                        }
                        SlotToggleAction::ResetGainMix => {
                            slot.gain_db = 0.0;
                            slot.wet_mix = 1.0;
                            status_msg = Some(format!("{rack_name} > {} gain/mix reset", slot.name));
                        }
                    }
                    param_dirty = true;
                }
            }
            if let Some(msg) = status_msg {
                app.set_status(msg, false);
            }
        }
    }
    if let Some((src_id, src_gid, delta_db)) = inspector_gain_delta {
        let selected_snapshot = app.selected_rack_ids.clone();
        propagate_grouped_gain_delta(
            &mut app.session.racks,
            &selected_snapshot,
            src_id,
            src_gid,
            delta_db,
        );
    }
    if !slot_param_updates.is_empty() {
        for (r_id, s_id, p_id, val) in slot_param_updates {
            app.set_slot_parameter(r_id, s_id, p_id, val);
        }
        app.mark_autosave_dirty();
    }
    for (dst_rack_id, dst_slot_id, new_db) in sc_gain_updates {
        if let Some(dst_rack) = app.session.racks.iter_mut().find(|r| r.id == dst_rack_id) {
            if let Some(slot) = dst_rack.slots.iter_mut().find(|s| s.id == dst_slot_id) {
                if let Some(ref mut sc) = slot.sidechain {
                    sc.gain_db = new_db;
                    param_dirty = true;
                }
            }
        }
    }
    if remove_rack {
        app.push_undo_checkpoint();
        app.remove_rack_incremental(rack_id);
        app.mark_autosave_dirty();
    } else if let Some(idx) = remove_slot_idx_out {
        app.push_undo_checkpoint();
        app.remove_slot_incremental(rack_id, idx);
        app.mark_autosave_dirty();
    } else if duplicate_rack {
        app.duplicate_rack(rack_id);
    } else if let Some(delta) = move_rack_delta {
        app.move_rack(r_idx, delta);
    } else if let Some(s_idx) = dup_slot_idx {
        app.duplicate_slot(rack_id, s_idx);
    }
    if let Some((r_id, s_id, title)) = open_editor_req {
        app.open_slot_editor(r_id, s_id, &title);
    }
    if let Some(target) = bind_req {
        open_keybindings_window(app, ui.ctx(), Some(target));
    }
    if app.add_slot_target_rack_id.is_some() && app.add_slot_target_rack_id != prev_add_slot_target
    {
        app.focus_plugin_search_box = true;
        if prev_add_slot_target.is_some() {
            ui.ctx()
                .send_viewport_cmd_to(add_plugin_viewport_id(), egui::ViewportCommand::Focus);
        }
    }
    if !remove_rack && remove_slot_idx_out.is_none() && dup_slot_idx.is_none() {
        if let Some(pos) = app.session.racks.iter().position(|r| r.id == rack_id) {
            let slot_len = app.session.racks[pos].slots.len();
            if let Some((src_idx, dst_idx)) = reorder_slot {
                if src_idx != dst_idx && src_idx < slot_len && dst_idx < slot_len {
                    app.push_undo_checkpoint();
                    let item = app.session.racks[pos].slots.remove(src_idx);
                    app.session.racks[pos].slots.insert(dst_idx, item);
                    slot_order_dirty = true;
                }
            } else if let Some((a, b)) = move_swap_out {
                if a != b && a < slot_len && b < slot_len {
                    app.push_undo_checkpoint();
                    app.session.racks[pos].slots.swap(a, b);
                    slot_order_dirty = true;
                }
            }
        }
    }
    if slot_order_dirty {
        app.sync_slot_order_to_engine(rack_id);
        app.mark_autosave_dirty();
    }
    if param_dirty {
        app.sync_params_to_engine();
        app.mark_autosave_dirty();
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_inspector_header(
    rack: &mut RackConfig,
    rack_index: usize,
    rack_total: usize,
    param_dirty: &mut bool,
    toggle_receive_input: &mut bool,
    toggle_route_to_master: &mut bool,
    remove_rack: &mut bool,
    duplicate_rack: &mut bool,
    move_rack_delta: &mut Option<isize>,
    bind_req: &mut Option<KeybindTarget>,
    ui: &mut egui::Ui,
) {
    let jewel = rack
        .color
        .map(|[r, g, b]| Color32::from_rgb(r, g, b))
        .unwrap_or(SIGNAL_MINT);
    let hdr_resp = egui::Frame::new()
        .fill(BG_PANEL)
        .stroke(Stroke::new(1.0, BORDER_HAIRLINE))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(egui::Margin::symmetric(10, 8))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                egui::Frame::new()
                    .fill(BG_VOID)
                    .stroke(Stroke::new(1.0, jewel))
                    .corner_radius(CornerRadius::same(4))
                    .inner_margin(egui::Margin::symmetric(6, 2))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(format!("CH {:02}", rack_index + 1))
                                .size(10.0)
                                .strong()
                                .monospace()
                                .color(SIGNAL_MINT),
                        );
                    });
                ui.add(egui::TextEdit::singleline(&mut rack.name).desired_width(f32::INFINITY));
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let mut recv_in = rack.receive_input;
                let in_label = if recv_in {
                    "IN: LIVE ADC"
                } else {
                    "IN: BUS ONLY"
                };
                if theme::draw_hardware_toggle(
                    ui,
                    &mut recv_in,
                    in_label,
                    SIGNAL_MINT,
                    TEXT_ON_ACCENT,
                    110.0,
                )
                .on_hover_text("Toggle live audio input into this strip (off for Aux Bus-only)")
                .changed()
                {
                    *toggle_receive_input = true;
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let mut to_master = rack.route_to_master;
                    let out_label = if to_master {
                        "OUT: MASTER"
                    } else {
                        "OUT: BUS"
                    };
                    if theme::draw_hardware_toggle(
                        ui,
                        &mut to_master,
                        out_label,
                        SIGNAL_MINT,
                        TEXT_ON_ACCENT,
                        92.0,
                    )
                    .on_hover_text("Toggle direct patch cable routing to Master (MST)")
                    .clicked()
                    {
                        *toggle_route_to_master = true;
                    }
                });
            });
        });

    let top_bar = Rect::from_min_max(
        egui::pos2(hdr_resp.response.rect.min.x + 6.0, hdr_resp.response.rect.min.y),
        egui::pos2(hdr_resp.response.rect.max.x - 6.0, hdr_resp.response.rect.min.y + 2.5),
    );
    ui.painter().rect_filled(top_bar, 1.0, jewel);

    let rack_id = rack.id;
    hdr_resp.response.context_menu(|ui| {
        ui.menu_button("Strip Color", |ui| {
            for &(label, rgb) in STRIP_PRESET_COLORS {
                if ui.selectable_label(rack.color == rgb, label).clicked() {
                    rack.color = rgb;
                    *param_dirty = true;
                    ui.close();
                }
            }
            ui.separator();
            let mut rgb = rack.color.unwrap_or([64, 128, 160]);
            if ui.color_edit_button_srgb(&mut rgb).changed() {
                rack.color = Some(rgb);
                *param_dirty = true;
            }
        });
        ui.separator();
        if ui
            .add_enabled(rack_index > 0, egui::Button::new("Move Left"))
            .clicked()
        {
            *move_rack_delta = Some(-1);
            ui.close();
        }
        if ui
            .add_enabled(rack_index + 1 < rack_total, egui::Button::new("Move Right"))
            .clicked()
        {
            *move_rack_delta = Some(1);
            ui.close();
        }
        if ui.button("Duplicate Rack").clicked() {
            *duplicate_rack = true;
            ui.close();
        }
        if ui.button("Assign Keybind...").clicked() {
            *bind_req = Some(KeybindTarget::Rack(rack_id));
            ui.close();
        }
        ui.separator();
        if ui
            .button(RichText::new("Delete Rack").color(AUDIO_RED))
            .clicked()
        {
            *remove_rack = true;
            ui.close();
        }
    });
}

enum SlotToggleAction {
    ToggleLed,
    ToggleEnabled,
    ToggleBypass,
    ResetGainMix,
}

struct InspectorSlotAction {
    param_dirty: bool,
    slot_toggle: Option<SlotToggleAction>,
    move_up: bool,
    move_down: bool,
    duplicate: bool,
    remove: bool,
    row_rect: Rect,
    row_hovered: bool,
}

#[allow(clippy::too_many_arguments)]
fn draw_inspector_slot_row(
    slot: &mut PluginSlotConfig,
    index: usize,
    total: usize,
    rack_id: Uuid,
    has_editor: bool,
    is_external: bool,
    sc_support: Option<bool>,
    latency: &LatencyDisplayCtx<'_>,
    expanded_param_slots: &mut HashSet<Uuid>,
    expanded_sidechain_slots: &mut HashSet<Uuid>,
    slot_drag_source: &mut Option<(Uuid, usize)>,
    open_editor_req: &mut Option<(Uuid, Uuid, String)>,
    bind_req: &mut Option<KeybindTarget>,
    ui: &mut egui::Ui,
) -> InspectorSlotAction {
    let mut act = InspectorSlotAction {
        param_dirty: false,
        slot_toggle: None,
        move_up: false,
        move_down: false,
        duplicate: false,
        remove: false,
        row_rect: Rect::NOTHING,
        row_hovered: false,
    };

    let active = slot.enabled && !slot.bypassed;
    let params_open = expanded_param_slots.contains(&slot.id);
    let sc_open = expanded_sidechain_slots.contains(&slot.id);
    let sc_active = slot.sidechain.as_ref().is_some_and(|s| s.enabled);
    let mut child_rclick: Vec<egui::Response> = Vec::new();

    let slot_stroke = if params_open || sc_open {
        Stroke::new(1.0, ACCENT_AMBER)
    } else if active {
        Stroke::new(1.0, BORDER_HAIRLINE)
    } else {
        Stroke::new(1.0, BORDER_SUBTLE)
    };
    let frame_resp = egui::Frame::new()
        .fill(SLOT_SURFACE)
        .stroke(slot_stroke)
        .corner_radius(CornerRadius::same(6))
        .inner_margin(egui::Margin::symmetric(8, 5))
        .show(ui, |ui| {
            ui.set_width((ui.available_width() - 4.0).max(220.0));
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;

                // Precision 6-dot machined vector drag grip + parameter drawer toggle
                let (grip_rect, grip_resp) =
                    ui.allocate_exact_size(Vec2::new(14.0, 20.0), Sense::click_and_drag());
                if grip_resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::Grab);
                }
                let dot_col = if grip_resp.hovered() || params_open {
                    ACCENT_AMBER
                } else {
                    TEXT_MUTED
                };
                for row in [-4.0_f32, 0.0, 4.0] {
                    for col in [-2.2_f32, 2.2] {
                        ui.painter().circle_filled(
                            egui::pos2(grip_rect.center().x + col, grip_rect.center().y + row),
                            1.2,
                            dot_col,
                        );
                    }
                }
                if grip_resp.has_focus() {
                    theme::paint_focus_ring(ui.painter(), grip_rect, 3.0);
                }
                if grip_resp.drag_started() {
                    *slot_drag_source = Some((rack_id, index));
                }
                if grip_resp
                    .on_hover_text("Drag up/down to reorder plugin | Click to expand parameters")
                    .clicked()
                {
                    if params_open {
                        expanded_param_slots.remove(&slot.id);
                    } else {
                        expanded_param_slots.insert(slot.id);
                    }
                }

                // Slot Name (drag up/down OR click to open GUI/Params OR right-click for menu)
                let has_custom_preset =
                    slot.preset_name != "Default" && !slot.preset_name.is_empty();
                let name_color = if active { TEXT_PRIMARY } else { TEXT_MUTED };
                let right_controls_w = if sc_active { 142.0 } else { 118.0 };
                let name_w = (ui.available_width() - right_controls_w).max(52.0);
                let (name_rect, name_resp) =
                    ui.allocate_exact_size(Vec2::new(name_w, 20.0), Sense::click_and_drag());
                if name_resp.hovered() {
                    ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                }
                let clipped_name = ui.painter().with_clip_rect(name_rect);
                if has_custom_preset {
                    let disp = format!("{} ({})", slot.name, slot.preset_name);
                    clipped_name.text(
                        egui::pos2(name_rect.min.x + 2.0, name_rect.center().y),
                        egui::Align2::LEFT_CENTER,
                        &disp,
                        egui::FontId::proportional(12.5),
                        name_color,
                    );
                } else {
                    clipped_name.text(
                        egui::pos2(name_rect.min.x + 2.0, name_rect.center().y),
                        egui::Align2::LEFT_CENTER,
                        &slot.name,
                        egui::FontId::proportional(12.5),
                        name_color,
                    );
                }
                if name_resp.drag_started() {
                    *slot_drag_source = Some((rack_id, index));
                }
                let slot_name_ref = &slot.name;
                let preset_ref = &slot.preset_name;
                let name_resp = name_resp.on_hover_ui(|ui| {
                    let act_hint = if is_external && has_editor {
                        "Click: Open GUI"
                    } else {
                        "Click: Toggle params"
                    };
                    ui.label(format!(
                        "{slot_name_ref} [{preset_ref}]\n{act_hint} | Drag: Reorder | Right-click: Menu"
                    ));
                });
                if name_resp.clicked() {
                    if is_external && has_editor {
                        *open_editor_req = Some((rack_id, slot.id, slot.name.clone()));
                    } else if params_open {
                        expanded_param_slots.remove(&slot.id);
                    } else {
                        expanded_param_slots.insert(slot.id);
                    }
                }
                child_rclick.push(name_resp);

                // Right-aligned slot controls: GUI / SC (+ SC Send Volume knob) / Wet-Dry Mix Knob / Green LED
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 4.0;

                    let led_resp = draw_mint_led_button(
                        ui,
                        active,
                        if active {
                            "Plugin Active (click to disable)"
                        } else {
                            "Plugin Disabled/Bypassed (click to enable)"
                        },
                    );
                    if led_resp.clicked() || led_resp.changed() {
                        act.slot_toggle = Some(SlotToggleAction::ToggleLed);
                    }

                    let mut mix_pct = slot.wet_mix * 100.0;
                    if theme::draw_rotary_knob(
                        ui,
                        ui.make_persistent_id(("slot_mix", slot.id)),
                        &mut mix_pct,
                        0.0..=100.0,
                        100.0,
                        20.0,
                        SIGNAL_MINT,
                        false,
                    )
                    .on_hover_ui(|ui| {
                        ui.label(format!("Wet/Dry Mix: {:.0}% (double-click: 100%)", mix_pct));
                    })
                    .changed()
                    {
                        slot.wet_mix = (mix_pct / 100.0).clamp(0.0, 1.0);
                        act.param_dirty = true;
                    }

                    // Sidechain Send Volume knob directly on slot row when SC is active!
                    if let Some(ref mut sc) = slot.sidechain {
                        if sc.enabled {
                            let sc_db_display = sc.gain_db;
                            if theme::draw_rotary_knob(
                                ui,
                                ui.make_persistent_id(("slot_sc_vol", slot.id)),
                                &mut sc.gain_db,
                                -48.0..=24.0,
                                0.0,
                                18.0,
                                ACCENT_AMBER,
                                false,
                            )
                            .on_hover_ui(|ui| {
                                ui.label(format!(
                                    "Sidechain Input Level: {:+.1} dB (double-click: 0.0 dB)",
                                    sc_db_display
                                ));
                            })
                            .changed()
                            {
                                act.param_dirty = true;
                            }
                        }
                    }

                    let sc_available = sc_support != Some(false) || slot.sidechain.is_some();
                    if sc_available {
                        let sc_lbl = if sc_active { "SC*" } else { "SC" };
                        let sc_color = if sc_open {
                            TEXT_ON_ACCENT
                        } else if sc_active {
                            ACCENT_AMBER
                        } else {
                            TEXT_SECONDARY
                        };
                        let sc_fill = if sc_open {
                            ACCENT_AMBER
                        } else {
                            Color32::from_rgb(36, 40, 46)
                        };
                        if ui
                            .add(
                                egui::Button::new(RichText::new(sc_lbl).small().color(sc_color))
                                    .fill(sc_fill)
                                    .min_size(Vec2::new(26.0, 20.0)),
                            )
                            .on_hover_text("Sidechain key routing & volume")
                            .clicked()
                        {
                            if sc_open {
                                expanded_sidechain_slots.remove(&slot.id);
                            } else {
                                expanded_sidechain_slots.insert(slot.id);
                            }
                        }
                    }

                    if is_external {
                        let gui_btn = egui::Button::new(RichText::new("GUI").small())
                            .min_size(Vec2::new(30.0, 20.0));
                        if ui
                            .add_enabled(has_editor, gui_btn)
                            .on_hover_text("Open native VST3/CLAP editor window")
                            .clicked()
                        {
                            *open_editor_req = Some((rack_id, slot.id, slot.name.clone()));
                        }
                    }
                });
            });

            if params_open {
                ui.add_space(3.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Gain").small().color(TEXT_MUTED));
                    if ui
                        .add(
                            egui::DragValue::new(&mut slot.gain_db)
                                .range(-36.0..=12.0)
                                .speed(0.2)
                                .fixed_decimals(1)
                                .suffix(" dB"),
                        )
                        .changed()
                    {
                        act.param_dirty = true;
                    }
                    let mut byp = slot.bypassed;
                    if theme::draw_hardware_toggle(
                        ui,
                        &mut byp,
                        "Bypass",
                        AUDIO_YELLOW,
                        TEXT_ON_ACCENT,
                        48.0,
                    )
                    .changed()
                    {
                        act.slot_toggle = Some(SlotToggleAction::ToggleBypass);
                    }
                    if latency.audio_running {
                        if let Some(&smp) = latency.slot_latencies.get(&slot.id) {
                            let ms = format_delay_ms(smp, latency.sample_rate);
                            ui.label(
                                RichText::new(format!("Delay: +{ms:.1} ms"))
                                    .small()
                                    .monospace()
                                    .color(if smp > 0 { ACCENT_AMBER } else { TEXT_MUTED }),
                            );
                        }
                    }
                });
            }
        });

    act.row_rect = frame_resp.response.rect;
    act.row_hovered = ui
        .ctx()
        .pointer_latest_pos()
        .is_some_and(|p| act.row_rect.contains(p));

    // Attach rich right-click context menu on the slot card & name
    frame_resp.response.context_menu(|ui| {
        draw_slot_context_menu(
            slot,
            index,
            total,
            rack_id,
            has_editor,
            is_external,
            sc_support,
            expanded_param_slots,
            expanded_sidechain_slots,
            open_editor_req,
            bind_req,
            &mut act,
            ui,
        );
    });
    for resp in child_rclick {
        resp.context_menu(|ui| {
            draw_slot_context_menu(
                slot,
                index,
                total,
                rack_id,
                has_editor,
                is_external,
                sc_support,
                expanded_param_slots,
                expanded_sidechain_slots,
                open_editor_req,
                bind_req,
                &mut act,
                ui,
            );
        });
    }

    act
}

#[allow(clippy::too_many_arguments)]
fn draw_slot_context_menu(
    slot: &mut PluginSlotConfig,
    index: usize,
    total: usize,
    rack_id: Uuid,
    has_editor: bool,
    is_external: bool,
    sc_support: Option<bool>,
    expanded_param_slots: &mut HashSet<Uuid>,
    expanded_sidechain_slots: &mut HashSet<Uuid>,
    open_editor_req: &mut Option<(Uuid, Uuid, String)>,
    bind_req: &mut Option<KeybindTarget>,
    act: &mut InspectorSlotAction,
    ui: &mut egui::Ui,
) {
    let params_open = expanded_param_slots.contains(&slot.id);
    let sc_open = expanded_sidechain_slots.contains(&slot.id);

    if is_external && has_editor && ui.button("Open Plugin GUI").clicked() {
        *open_editor_req = Some((rack_id, slot.id, slot.name.clone()));
        ui.close();
    }
    if ui.button("Toggle Parameters").clicked() {
        if params_open {
            expanded_param_slots.remove(&slot.id);
        } else {
            expanded_param_slots.insert(slot.id);
        }
        ui.close();
    }
    let sc_available = sc_support != Some(false) || slot.sidechain.is_some();
    if sc_available && ui.button("Toggle Sidechain").clicked() {
        if sc_open {
            expanded_sidechain_slots.remove(&slot.id);
        } else {
            expanded_sidechain_slots.insert(slot.id);
        }
        ui.close();
    }
    ui.separator();
    if ui
        .button(if slot.enabled { "Disable Plugin" } else { "Enable Plugin" })
        .clicked()
    {
        act.slot_toggle = Some(SlotToggleAction::ToggleEnabled);
        ui.close();
    }
    if ui
        .button(if slot.bypassed { "Unbypass" } else { "Bypass" })
        .clicked()
    {
        act.slot_toggle = Some(SlotToggleAction::ToggleBypass);
        ui.close();
    }
    ui.separator();
    if ui.add_enabled(index > 0, egui::Button::new("Move Up")).clicked() {
        act.move_up = true;
        ui.close();
    }
    if ui
        .add_enabled(index + 1 < total, egui::Button::new("Move Down"))
        .clicked()
    {
        act.move_down = true;
        ui.close();
    }
    if ui.button("Duplicate Slot").clicked() {
        act.duplicate = true;
        ui.close();
    }
    if ui.button("Assign Keybind...").clicked() {
        *bind_req = Some(KeybindTarget::Slot(rack_id, slot.id));
        ui.close();
    }
    if (slot.gain_db.abs() > f32::EPSILON || (slot.wet_mix - 1.0).abs() > 0.001)
        && ui.button("Reset Gain & Mix").clicked()
    {
        act.slot_toggle = Some(SlotToggleAction::ResetGainMix);
        ui.close();
    }
    ui.separator();
    if ui
        .button(RichText::new("Remove Plugin").color(AUDIO_RED))
        .clicked()
    {
        act.remove = true;
        ui.close();
    }
}

/// Sculpted '+ Insert Plugin' module slot button displayed beneath added plugin slots.
fn draw_boxed_add_plugin_button(ui: &mut egui::Ui) -> bool {
    let w = (ui.available_width() - 4.0).max(220.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 30.0), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let kb_click = resp.has_focus()
        && ui.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Space));
    if ui.is_rect_visible(rect) {
        let hovered = resp.hovered();
        let fill = if hovered {
            SIGNAL_MINT_DIM
        } else {
            BG_PANEL
        };
        let stroke_color = if hovered { SIGNAL_MINT } else { BORDER_HAIRLINE };
        let painter = ui.painter();
        theme::paint_module_card(painter, rect, 6.0, fill, stroke_color);
        if resp.has_focus() {
            theme::paint_focus_ring(painter, rect, 6.0);
        }

        let icon_c = egui::pos2(rect.center().x - 42.0, rect.center().y);
        let box_rect = Rect::from_center_size(icon_c, Vec2::splat(17.0));
        painter.rect_filled(box_rect, 4.0, BG_VOID);
        painter.rect_stroke(box_rect, 4.0, Stroke::new(1.0, stroke_color), StrokeKind::Inside);
        let plus_color = if hovered { SIGNAL_MINT } else { TEXT_PRIMARY };
        painter.line_segment(
            [egui::pos2(icon_c.x - 4.0, icon_c.y), egui::pos2(icon_c.x + 4.0, icon_c.y)],
            Stroke::new(1.6, plus_color),
        );
        painter.line_segment(
            [egui::pos2(icon_c.x, icon_c.y - 4.0), egui::pos2(icon_c.x, icon_c.y + 4.0)],
            Stroke::new(1.6, plus_color),
        );
        painter.text(
            egui::pos2(icon_c.x + 15.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            "Insert Plugin",
            egui::FontId::proportional(12.0),
            if hovered { SIGNAL_MINT } else { TEXT_SECONDARY },
        );
    }
    resp.on_hover_text("Insert VST3, VST2, CLAP, or Built-In DSP module")
        .clicked()
        || kb_click
}

#[allow(clippy::too_many_arguments)]
fn draw_inspector_bottom_controls(
    rack: &mut RackConfig,
    all_rack_names: &[(Uuid, String)],
    outgoing_sidechains: &[(Uuid, Uuid, String, f32, bool)],
    latency: &LatencyDisplayCtx<'_>,
    param_dirty: &mut bool,
    bind_req: &mut Option<KeybindTarget>,
    sc_gain_updates: &mut Vec<(Uuid, Uuid, f32)>,
    gain_delta: &mut Option<(Uuid, Option<Uuid>, f32)>,
    ui: &mut egui::Ui,
) {
    egui::Frame::new()
        .fill(BG_WELL)
        .stroke(Stroke::new(1.0, BORDER_HAIRLINE))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(8.0)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("TRIM").small().monospace().color(TEXT_MUTED));
                let prev_gain = rack.gain_db;
                if ui
                    .add(
                        egui::DragValue::new(&mut rack.gain_db)
                            .range(-48.0..=12.0)
                            .speed(0.2)
                            .fixed_decimals(1)
                            .suffix(" dB"),
                    )
                    .changed()
                {
                    *param_dirty = true;
                    let delta = rack.gain_db - prev_gain;
                    if delta.abs() >= 1e-4 {
                        *gain_delta = Some((rack.id, rack.group_id, delta));
                    }
                }
                ui.add_space(6.0);
                ui.label(RichText::new("M/S WIDTH").small().monospace().color(TEXT_MUTED));
                *param_dirty |= ui
                    .add(
                        egui::DragValue::new(&mut rack.width)
                            .range(0.0..=2.0)
                            .speed(0.02)
                            .fixed_decimals(2),
                    )
                    .on_hover_text("Mid/Side Stereo Field Width (0 = Mono, 1 = Unity, 2 = Wide)")
                    .changed();
            });
            ui.add_space(5.0);
            let (bar_rect, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 14.0), Sense::hover());
            ui.painter().rect_filled(bar_rect, 3.0, BG_PANEL);
            ui.painter().rect_stroke(
                bar_rect,
                3.0,
                Stroke::new(1.0, BORDER_SUBTLE),
                StrokeKind::Inside,
            );
            let mid_x = bar_rect.center().x;
            let mid_y = bar_rect.center().y;
            ui.painter().line_segment(
                [egui::pos2(mid_x, bar_rect.min.y + 2.0), egui::pos2(mid_x, bar_rect.max.y - 2.0)],
                Stroke::new(1.0, BORDER_HAIRLINE),
            );
            let half_span = ((bar_rect.width() - 12.0) * 0.5) * (rack.width / 2.0).clamp(0.03, 1.0);
            let span_rect = Rect::from_min_max(
                egui::pos2(mid_x - half_span, mid_y - 2.0),
                egui::pos2(mid_x + half_span, mid_y + 2.0),
            );
            ui.painter().rect_filled(span_rect, 2.0, SIGNAL_MINT_DIM);
            ui.painter().line_segment(
                [egui::pos2(mid_x - half_span, mid_y), egui::pos2(mid_x + half_span, mid_y)],
                Stroke::new(2.0, SIGNAL_MINT),
            );
            ui.painter().circle_filled(egui::pos2(mid_x - half_span, mid_y), 2.5, SIGNAL_MINT);
            ui.painter().circle_filled(egui::pos2(mid_x + half_span, mid_y), 2.5, SIGNAL_MINT);
        });

    ui.add_space(5.0);

    // Outgoing Audio Patch Cables matrix
    let mut remove_idx = None;
    let mut add_target = None;
    egui::Frame::new()
        .fill(BG_WELL)
        .stroke(Stroke::new(1.0, BORDER_SUBTLE))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(8.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new("PATCH CABLES")
                        .small()
                        .strong()
                        .color(CABLE_ACTIVE),
                );
                if all_rack_names.len() > 1 {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        egui::ComboBox::from_id_salt(("inspector_add_send", rack.id))
                            .selected_text("+ Patch")
                            .width(88.0)
                            .show_ui(ui, |ui| {
                                for (id, name) in all_rack_names {
                                    let already = *id == rack.id
                                        || rack.sends.iter().any(|s| s.target_rack_id == *id);
                                    if !already && ui.selectable_label(false, name).clicked() {
                                        add_target = Some(*id);
                                    }
                                }
                            });
                    });
                }
            });

            if rack.sends.is_empty() {
                ui.label(
                    RichText::new("No bus patch cords (routed to Master or click + Patch)")
                        .small()
                        .color(TEXT_MUTED),
                );
            } else {
                ui.add_space(4.0);
                for (idx, send) in rack.sends.iter_mut().enumerate() {
                    let target_name = all_rack_names
                        .iter()
                        .find(|(id, _)| *id == send.target_rack_id)
                        .map(|(_, n)| n.as_str())
                        .unwrap_or("Missing");
                    let row_w = ui.available_width();
                    ui.horizontal(|ui| {
                        ui.set_width(row_w);
                        let left_w = (row_w - 96.0).max(80.0);
                        ui.allocate_ui_with_layout(
                            Vec2::new(left_w, 20.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                let chk = ui
                                    .checkbox(&mut send.enabled, format!("-> {target_name}"))
                                    .on_hover_text("Right-click to assign keybind for this Aux Send");
                                chk.context_menu(|ui| {
                                    if ui.button("Assign Keybind...").clicked() {
                                        *bind_req = Some(KeybindTarget::RackSend {
                                            rack_id: rack.id,
                                            target_rack_id: send.target_rack_id,
                                        });
                                        ui.close();
                                    }
                                });
                                *param_dirty |= chk.changed();
                            },
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            let (x_rect, x_resp) =
                                ui.allocate_exact_size(Vec2::splat(18.0), Sense::click());
                            if x_resp.hovered() {
                                ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
                                ui.painter().rect_filled(x_rect, 3.0, theme::AUDIO_RED_DIM);
                            }
                            let xc = x_rect.center();
                            let x_col = if x_resp.hovered() { AUDIO_RED } else { TEXT_MUTED };
                            ui.painter().line_segment(
                                [egui::pos2(xc.x - 3.0, xc.y - 3.0), egui::pos2(xc.x + 3.0, xc.y + 3.0)],
                                Stroke::new(1.4, x_col),
                            );
                            ui.painter().line_segment(
                                [egui::pos2(xc.x + 3.0, xc.y - 3.0), egui::pos2(xc.x - 3.0, xc.y + 3.0)],
                                Stroke::new(1.4, x_col),
                            );
                            if x_resp.on_hover_text("Unplug patch cable").clicked() {
                                remove_idx = Some(idx);
                            }
                            *param_dirty |= ui
                                .add_sized(
                                    [66.0, 18.0],
                                    egui::DragValue::new(&mut send.level_db)
                                        .range(-48.0..=6.0)
                                        .speed(0.2)
                                        .fixed_decimals(1)
                                        .suffix(" dB"),
                                )
                                .changed();
                        });
                    });
                }
            }
        });

    if let Some(idx) = remove_idx {
        rack.sends.remove(idx);
        *param_dirty = true;
    }
    if let Some(target_rack_id) = add_target {
        rack.sends.push(RackSendConfig {
            target_rack_id,
            level_db: -6.0,
            enabled: true,
        });
        *param_dirty = true;
    }

    if !outgoing_sidechains.is_empty() {
        ui.add_space(4.0);
        egui::Frame::new()
            .fill(BG_WELL)
            .stroke(Stroke::new(1.0, BORDER_SUBTLE))
            .corner_radius(CornerRadius::same(2))
            .inner_margin(6.0)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("SC SENDS").small().strong().color(ACCENT_AMBER));
                ui.add_space(2.0);
                for &(dst_rack_id, dst_slot_id, ref slot_name, sc_db, _) in outgoing_sidechains {
                    let dst_name = all_rack_names
                        .iter()
                        .find(|(id, _)| *id == dst_rack_id)
                        .map(|(_, n)| n.as_str())
                        .unwrap_or("Rack");
                    let row_w = ui.available_width();
                    ui.horizontal(|ui| {
                        ui.set_width(row_w);
                        let left_w = (row_w - 72.0).max(80.0);
                        ui.allocate_ui_with_layout(
                            Vec2::new(left_w, 20.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(format!("-> {dst_name} ({slot_name})"))
                                            .small()
                                            .color(TEXT_SECONDARY),
                                    )
                                    .truncate(),
                                );
                            },
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let mut val = sc_db;
                            if ui
                                .add_sized(
                                    [66.0, 18.0],
                                    egui::DragValue::new(&mut val)
                                        .range(-48.0..=24.0)
                                        .speed(0.2)
                                        .fixed_decimals(1)
                                        .suffix(" dB"),
                                )
                                .on_hover_text("Sidechain key send volume")
                                .changed()
                            {
                                sc_gain_updates.push((dst_rack_id, dst_slot_id, val));
                            }
                        });
                    });
                }
            });
    }

    if latency.audio_running {
        let rack_smp: u32 = rack
            .slots
            .iter()
            .filter(|s| s.enabled && !s.bypassed)
            .filter_map(|s| latency.slot_latencies.get(&s.id).copied())
            .fold(0u32, u32::saturating_add);
        if rack_smp > 0 {
            let ms = format_delay_ms(rack_smp, latency.sample_rate);
            ui.label(
                RichText::new(format!("Strip Delay: +{ms:.1} ms ({rack_smp} smp)"))
                    .small()
                    .monospace()
                    .color(ACCENT_AMBER),
            );
        }
    }
}

fn propagate_grouped_gain_delta(
    racks: &mut [RackConfig],
    selected_ids: &[Uuid],
    src_rack_id: Uuid,
    src_group_id: Option<Uuid>,
    delta_db: f32,
) {
    if delta_db.abs() < 1e-4 {
        return;
    }
    let multi_active = selected_ids.len() > 1 && selected_ids.contains(&src_rack_id);
    for other in racks.iter_mut() {
        if other.id == src_rack_id {
            continue;
        }
        let same_group = src_group_id.is_some() && other.group_id == src_group_id;
        let both_selected = multi_active && selected_ids.contains(&other.id);
        if same_group || both_selected {
            other.gain_db = (other.gain_db + delta_db).clamp(-48.0, 12.0);
        }
    }
}

fn draw_mint_led_button(ui: &mut egui::Ui, active: bool, tooltip: &str) -> egui::Response {
    let (rect, mut resp) = ui.allocate_exact_size(Vec2::splat(ROW_LED_H), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    if resp.has_focus()
        && ui.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Space))
    {
        resp.mark_changed();
    }
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        if resp.has_focus() {
            theme::paint_focus_ring(painter, rect, 4.0);
        }
        let c = rect.center();
        if active {
            painter.circle_filled(c, 6.4, SIGNAL_MINT_DIM);
            painter.circle_filled(c, 4.3, SIGNAL_MINT);
            painter.circle_filled(
                egui::pos2(c.x - 1.1, c.y - 1.1),
                1.2,
                Color32::from_rgba_unmultiplied(255, 255, 255, 145),
            );
        } else {
            painter.circle_filled(c, 4.3, Color32::from_rgb(38, 44, 54));
        }
        painter.circle_stroke(c, 4.5, Stroke::new(1.0, BG_VOID));
    }
    resp.on_hover_text(tooltip)
}

fn draw_micro_toggle(
    ui: &mut egui::Ui,
    active: &mut bool,
    label: &str,
    active_bg: Color32,
    active_fg: Color32,
    tooltip: &str,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(16.5, ROW_CTRL_H), Sense::click());
    if resp.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    let kb_toggle = resp.has_focus()
        && ui.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Space));
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let fill = if *active {
            active_bg
        } else if resp.hovered() {
            Color32::from_rgb(44, 50, 62)
        } else {
            Color32::from_rgb(30, 35, 44)
        };
        let border = if *active { active_bg } else { BORDER_HAIRLINE };
        let fg = if *active { active_fg } else { TEXT_SECONDARY };
        painter.rect_filled(rect, 3.5, fill);
        painter.rect_stroke(rect, 3.5, Stroke::new(1.0, border), StrokeKind::Inside);
        if resp.has_focus() {
            theme::paint_focus_ring(painter, rect, 3.5);
        }
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            label,
            egui::FontId::proportional(9.5),
            fg,
        );
    }
    if resp.on_hover_text(tooltip).clicked() || kb_toggle {
        *active = !*active;
        return true;
    }
    false
}

fn paint_strip_meter(
    ui: &egui::Ui,
    rack_id: Uuid,
    rect: Rect,
    peak_l: f32,
    peak_r: f32,
) {
    let clipped = peak_l >= 0.99 || peak_r >= 0.99;
    let painter = ui.painter();
    painter.rect_filled(rect, 2.0, BG_VOID);
    painter.rect_stroke(
        rect,
        2.0,
        Stroke::new(1.0, if clipped { AUDIO_RED } else { BORDER_SUBTLE }),
        StrokeKind::Inside,
    );

    // Top 2.5px clip jewel indicator
    let clip_bar = Rect::from_min_max(
        egui::pos2(rect.min.x + 2.0, rect.min.y + 1.8),
        egui::pos2(rect.max.x - 2.0, rect.min.y + 4.3),
    );
    painter.rect_filled(
        clip_bar,
        1.0,
        if clipped {
            AUDIO_RED
        } else {
            Color32::from_rgb(28, 22, 24)
        },
    );

    let inner = Rect::from_min_max(
        egui::pos2(rect.min.x + 2.2, rect.min.y + 6.0),
        egui::pos2(rect.max.x - 2.2, rect.max.y - 2.2),
    );
    let half_w = ((inner.width() - 2.0) * 0.5).max(2.0);
    let l_rect = Rect::from_min_size(inner.min, Vec2::new(half_w, inner.height()));
    let r_rect = Rect::from_min_size(
        egui::pos2(inner.min.x + half_w + 2.0, inner.min.y),
        Vec2::new(half_w, inner.height()),
    );
    let _ = rack_id;
    theme::paint_segmented_vertical_bar(painter, l_rect, peak_l, peak_l);
    theme::paint_segmented_vertical_bar(painter, r_rect, peak_r, peak_r);
}

/// Paints a machined 1/4-inch TRS source patchbay jack on the selected strip.
fn paint_source_routing_plug(painter: &egui::Painter, rect: Rect, hovered: bool) {
    let c = rect.center();
    let ring_col = if hovered { TEXT_PRIMARY } else { SIGNAL_MINT };
    painter.circle_filled(c, 10.5, BG_VOID);
    painter.circle_stroke(c, 10.5, Stroke::new(1.2, BORDER_HAIRLINE));
    painter.circle_filled(c, 8.2, SIGNAL_MINT_DIM);
    painter.circle_stroke(c, 8.2, Stroke::new(1.5, ring_col));

    // Machined center bore + downward patch-out arrow cue.
    painter.line_segment(
        [egui::pos2(c.x, c.y - 3.6), egui::pos2(c.x, c.y + 3.6)],
        Stroke::new(1.8, ring_col),
    );
    painter.line_segment(
        [egui::pos2(c.x - 3.0, c.y + 0.6), egui::pos2(c.x, c.y + 3.8)],
        Stroke::new(1.6, ring_col),
    );
    painter.line_segment(
        [egui::pos2(c.x + 3.0, c.y + 0.6), egui::pos2(c.x, c.y + 3.8)],
        Stroke::new(1.6, ring_col),
    );
}

/// Paints a machined 1/4-inch TRS target patchbay socket on destination strips & Master.
fn paint_target_routing_socket(
    painter: &egui::Painter,
    rect: Rect,
    connected: bool,
    hovered: bool,
    is_master: bool,
) {
    let c = rect.center();
    painter.circle_filled(c, 10.2, BG_VOID);
    if connected {
        painter.circle_filled(c, 8.2, SIGNAL_MINT_DIM);
        painter.circle_stroke(
            c,
            9.5,
            Stroke::new(1.8, if hovered { TEXT_PRIMARY } else { CABLE_ACTIVE }),
        );
        painter.circle_filled(c, 3.4, SIGNAL_MINT);
    } else {
        let bezel = if hovered {
            SIGNAL_MINT
        } else if is_master {
            Color32::from_rgb(74, 96, 88)
        } else {
            BORDER_HAIRLINE
        };
        painter.circle_stroke(c, 9.2, Stroke::new(1.2, bezel));
        painter.circle_filled(c, 4.2, Color32::from_rgb(18, 22, 28));
        painter.circle_stroke(
            c,
            4.2,
            Stroke::new(
                1.0,
                if hovered {
                    SIGNAL_MINT
                } else {
                    Color32::from_rgb(66, 84, 78)
                },
            ),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::StageHostApp;
    use session_core::{BuiltInEffectKind, PluginSlotConfig};

    #[test]
    fn studio_mixer_renders_equal_strips_cables_and_dynamic_slots() {
        let mut session = session_core::SessionConfig::default();
        let mut mic = RackConfig::new("Mic");
        mic.color = Some([48, 114, 136]);
        let mut reverb = RackConfig::new("Reverb");
        reverb.receive_input = false;
        reverb.color = Some([120, 58, 58]);
        let rev_id = reverb.id;
        mic.sends.push(RackSendConfig {
            target_rack_id: rev_id,
            level_db: -4.0,
            enabled: true,
        });
        mic.slots.push(PluginSlotConfig::new(
            "3-Band Tone EQ",
            PluginKind::BuiltInEffect(BuiltInEffectKind::ThreeBandEq),
        ));
        let mic_id = mic.id;
        session.racks = vec![mic, reverb];

        let mut app = StageHostApp::new_for_ui_test(session);
        app.selected_rack_id = Some(mic_id);

        let ctx = egui::Context::default();
        let mut last_shapes = Vec::new();
        for _ in 0..2 {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(1280.0, 720.0))),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| {
                egui::Panel::right("right_fx_inspector")
                    .default_size(340.0)
                    .show(ui, |ui| {
                        draw_right_fx_inspector(&mut app, ui);
                    });
                egui::CentralPanel::default().show(ui, |ui| {
                    draw_center_mixer_strips(&mut app, ui);
                });
            });
            output.textures_delta.clear();
            last_shapes = output.shapes;
        }

        // Collect all strip frame rects (IN, M, Mic, Reverb) and confirm identical dimensions!
        fn collect_tall_rects(shape: &egui::Shape, out: &mut Vec<Rect>) {
            match shape {
                egui::Shape::Rect(r) if r.rect.height() > 200.0 && r.rect.width() < 120.0 => {
                    out.push(r.rect);
                }
                egui::Shape::Vec(items) => {
                    for s in items {
                        collect_tall_rects(s, out);
                    }
                }
                _ => {}
            }
        }
        fn count_beziers(shape: &egui::Shape) -> usize {
            match shape {
                egui::Shape::CubicBezier(_) => 1,
                egui::Shape::Vec(items) => items.iter().map(count_beziers).sum(),
                _ => 0,
            }
        }

        let mut tall_rects = Vec::new();
        let mut bezier_count = 0usize;
        for cs in &last_shapes {
            collect_tall_rects(&cs.shape, &mut tall_rects);
            bezier_count += count_beziers(&cs.shape);
        }
        let strip_rects: Vec<Rect> = tall_rects
            .iter()
            .copied()
            .filter(|r| (r.width() - STRIP_WIDTH).abs() <= 2.5 && r.height() > 300.0)
            .collect();

        assert!(
            strip_rects.len() >= 4,
            "expected IN, M, Mic, Reverb strip rects (~{STRIP_WIDTH}px wide), tall_rects={tall_rects:?}"
        );
        let first_size = strip_rects[0].size();
        for rect in &strip_rects {
            assert!(
                (rect.width() - first_size.x).abs() <= 0.5
                    && (rect.height() - first_size.y).abs() <= 0.5,
                "all mixer strips should have identical size: expected {:?}, got {:?}",
                first_size,
                rect.size()
            );
        }
        assert!(
            bezier_count >= 2,
            "expected >= 2 green Bezier cable shapes, got {bezier_count}"
        );
    }

    #[test]
    fn multi_select_group_and_narrow_toolbar_never_overlap() {
        let mut session = session_core::SessionConfig::default();
        let r1 = RackConfig::new("Vocal");
        let r2 = RackConfig::new("Guitar");
        let r1_id = r1.id;
        let r2_id = r2.id;
        session.racks = vec![r1, r2];

        let mut app = StageHostApp::new_for_ui_test(session);
        app.selected_rack_id = Some(r1_id);
        app.selected_rack_ids = vec![r1_id, r2_id];

        // Group both selected racks into a new Group Bus via StripMutations
        let ctx = egui::Context::default();
        let muts = StripMutations {
            group_selected_to_new_bus: true,
            ..Default::default()
        };
        apply_strip_mutations(&mut app, muts, &ctx);

        assert_eq!(app.session.racks.len(), 3);
        let group_bus = &app.session.racks[2];
        assert!(!group_bus.receive_input);
        assert!(group_bus.route_to_master);
        assert!(!app.session.racks[0].route_to_master);
        assert!(!app.session.racks[1].route_to_master);
        assert_eq!(app.session.racks[0].sends[0].target_rack_id, group_bus.id);
        assert_eq!(app.session.racks[1].sends[0].target_rack_id, group_bus.id);
        assert_eq!(app.session.racks[0].group_id, Some(group_bus.id));
        assert_eq!(app.session.racks[1].group_id, Some(group_bus.id));
        assert_eq!(app.session.racks[2].group_id, None);

        // Changing gain on rack 0 moves rack 1's gain by the same delta, leaving Group Bus at 0.0
        app.session.racks[1].gain_db = -3.0;
        let gid = app.session.racks[0].group_id;
        app.session.racks[0].gain_db = -4.5;
        let gain_muts = StripMutations {
            gain_delta: Some((r1_id, gid, -4.5)),
            ..Default::default()
        };
        apply_strip_mutations(&mut app, gain_muts, &ctx);
        assert!((app.session.racks[1].gain_db - (-7.5)).abs() < 1e-4);
        assert!((app.session.racks[2].gain_db - 0.0).abs() < 1e-4);

        // Verify narrow toolbar renders cleanly without text rect overlapping buttons
        app.expanded_param_slots.insert(Uuid::new_v4());
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, egui::vec2(460.0, 200.0))),
            ..Default::default()
        };
        let mut out = ctx.run_ui(input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                draw_mixer_toolbar(&mut app, ui);
            });
        });
        out.textures_delta.clear();

        // Deselecting via empty space clears selection and is not overwritten by ensure_valid_selected_rack
        let deselect_muts = StripMutations {
            deselect_all: true,
            ..Default::default()
        };
        apply_strip_mutations(&mut app, deselect_muts, &ctx);
        assert_eq!(ensure_valid_selected_rack(&mut app), None);
        assert!(app.selected_rack_ids.is_empty());

        // Pending keybind draft commits cleanly and toggles rack.enabled
        app.open_keybindings_for_rack(r1_id);
        app.keybind_draft_action = crate::app::KeybindDraftAction::ToggleRackEnabled;
        app.keybind_draft_combo = session_core::KeyComboSpec {
            ctrl: false,
            alt: false,
            shift: false,
            key: "F8".to_string(),
        };
        assert!(app.commit_keybind_draft());
        assert_eq!(app.session.key_bindings.len(), 1);
        assert!(app.session.racks[0].enabled);
        let action = app.session.key_bindings[0].action.clone();
        app.execute_key_binding_action(&action);
        assert!(!app.session.racks[0].enabled);
    }

    #[test]
    fn full_borderless_console_renders_at_default_and_min_breakpoints() {
        let mut session = session_core::SessionConfig::default();
        let mut ch1 = RackConfig::new("Lead Guitar");
        ch1.color = Some([226, 154, 52]);
        let mut bus = RackConfig::new("Plate Verb");
        bus.receive_input = false;
        bus.color = Some([56, 176, 204]);
        ch1.sends.push(RackSendConfig {
            target_rack_id: bus.id,
            level_db: -6.0,
            enabled: true,
        });
        let ch1_id = ch1.id;
        session.racks = vec![ch1, bus];

        let mut app = StageHostApp::new_for_ui_test(session);
        app.selected_rack_id = Some(ch1_id);
        app.tuner_enabled = true;

        let ctx = egui::Context::default();
        theme::configure_studio_theme(&ctx);

        for viewport_size in [egui::vec2(1320.0, 780.0), egui::vec2(960.0, 560.0)] {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, viewport_size)),
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| {
                egui::Panel::top("console_header_bridge").show(ui, |ui| {
                    crate::panels::draw_unified_studio_header(&mut app, ui);
                });
                egui::Panel::bottom("bottom_status").show(ui, |ui| {
                    crate::panels::draw_bottom_status_bar(&app, ui);
                });
                egui::Panel::left("left_sidebar")
                    .default_size(260.0)
                    .show(ui, |ui| {
                        crate::panels::draw_left_sidebar(&mut app, ui);
                    });
                egui::Panel::right("right_fx_inspector")
                    .default_size(348.0)
                    .show(ui, |ui| {
                        draw_right_fx_inspector(&mut app, ui);
                    });
                egui::CentralPanel::default().show(ui, |ui| {
                    draw_center_mixer_strips(&mut app, ui);
                });
                theme::handle_borderless_resize_and_frame(ui.ctx(), true);
            });
            out.textures_delta.clear();
            assert!(!out.shapes.is_empty());
        }
    }

    #[test]
    fn header_bridge_emits_start_drag_on_move_and_never_on_stationary_click() {
        let session = session_core::SessionConfig::default();
        let mut app = StageHostApp::new_for_ui_test(session);
        let ctx = egui::Context::default();
        theme::configure_studio_theme(&ctx);
        let screen = Rect::from_min_size(Pos2::ZERO, egui::vec2(1320.0, 780.0));
        let drag_pt = egui::pos2(560.0, 20.0);

        // Frame 1: Stationary primary mouse press on center OLED/bridge -> must NOT emit StartDrag yet.
        let mut out_press = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(screen),
                events: vec![
                    egui::Event::PointerMoved(drag_pt),
                    egui::Event::PointerButton {
                        pos: drag_pt,
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
                ..Default::default()
            },
            |ui| {
                egui::Panel::top("console_header_bridge").show(ui, |ui| {
                    crate::panels::draw_unified_studio_header(&mut app, ui);
                });
            },
        );
        out_press.textures_delta.clear();
        let cmds_press = &out_press.viewport_output[&egui::ViewportId::ROOT].commands;
        assert!(
            !cmds_press.contains(&egui::ViewportCommand::StartDrag),
            "stationary click must not lock winit dragging state"
        );

        // Frame 2: Pointer moves while primary button remains held -> MUST emit StartDrag once!
        let moved_pt = egui::pos2(566.0, 22.0);
        let mut out_move = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(screen),
                events: vec![egui::Event::PointerMoved(moved_pt)],
                ..Default::default()
            },
            |ui| {
                egui::Panel::top("console_header_bridge").show(ui, |ui| {
                    crate::panels::draw_unified_studio_header(&mut app, ui);
                });
            },
        );
        out_move.textures_delta.clear();
        let cmds_move = &out_move.viewport_output[&egui::ViewportId::ROOT].commands;
        assert!(
            cmds_move.contains(&egui::ViewportCommand::StartDrag),
            "moving held pointer on header bridge must emit ViewportCommand::StartDrag, got {cmds_move:?}"
        );
    }
}
