use crate::icons::{IconKind, paint_icon};
use crate::state::{ActiveTextField, AppController};
use crate::ui::theme_apply::{ResolvedPalette, contrast_on};
use egui::{
    Align, Color32, CornerRadius, Image, Layout, Pos2, Rect, Response, RichText, Sense, Stroke,
    Ui, Vec2,
};
use ytm_core::audio::EQ_FREQUENCIES_HZ;
use ytm_core::model::{BrowseCard, SponsorSegment, Track};

pub fn format_duration_ms(ms: u64) -> String {
    let total = ms / 1000;
    let m = total / 60;
    let s = total % 60;
    format!("{m}:{s:02}")
}

/// iOS touch-safe icon button (`>= 44x44pt` hit area by default).
pub fn vector_icon_button(
    ui: &mut Ui,
    size: f32,
    icon: IconKind,
    color: Color32,
    bg_hover: Option<Color32>,
    tooltip: &str,
) -> Response {
    let hit = size.max(44.0);
    let glyph = (size * 0.56).clamp(16.0, 30.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(hit), Sense::click());
    if ui.is_rect_visible(rect) {
        if let Some(bg) = bg_hover {
            if resp.hovered() || resp.has_focus() || resp.is_pointer_button_down_on() {
                let rad = (size.min(hit) * 0.46).max(16.0);
                ui.painter().circle_filled(rect.center(), rad, bg);
            }
        }
        let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(glyph));
        paint_icon(ui.painter(), icon_rect, icon, color);
    }
    if !tooltip.is_empty() {
        resp.on_hover_text(tooltip)
    } else {
        resp
    }
}

/// Translucent circular frosted iOS chrome button (navigation actions, Like/More pills).
pub fn ios_circle_button(
    ui: &mut Ui,
    hit_size: f32,
    icon: IconKind,
    icon_color: Color32,
    bg_fill: Color32,
    tooltip: &str,
) -> Response {
    let hit = hit_size.max(44.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(hit), Sense::click());
    if ui.is_rect_visible(rect) {
        let visual_r = ((hit - 6.0) * 0.5).clamp(16.0, 22.0);
        let fill = if resp.is_pointer_button_down_on() {
            bg_fill.gamma_multiply(1.35)
        } else if resp.hovered() {
            bg_fill.gamma_multiply(1.15)
        } else {
            bg_fill
        };
        ui.painter().circle_filled(rect.center(), visual_r, fill);
        paint_icon(
            ui.painter(),
            Rect::from_center_size(rect.center(), Vec2::splat(visual_r * 1.05)),
            icon,
            icon_color,
        );
    }
    if !tooltip.is_empty() {
        resp.on_hover_text(tooltip)
    } else {
        resp
    }
}

/// Full-height iOS Action Button (`48pt` height, filled accent OR frosted tinted).
pub fn ios_cta_button(
    ui: &mut Ui,
    width: f32,
    label: &str,
    icon: Option<IconKind>,
    primary: bool,
    pal: &ResolvedPalette,
) -> Response {
    let h = 48.0;
    let w = width.max(96.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click());
    if ui.is_rect_visible(rect) {
        let cr = CornerRadius::same(13);
        let base_fill = if primary {
            pal.accent
        } else {
            pal.accent.gamma_multiply(0.18)
        };
        let fill = if resp.is_pointer_button_down_on() {
            base_fill.gamma_multiply(0.82)
        } else if resp.hovered() {
            base_fill.gamma_multiply(1.08)
        } else {
            base_fill
        };
        let fg = if primary { pal.on_accent } else { pal.accent };
        ui.painter().rect_filled(rect, cr, fill);

        let font = egui::FontId::proportional(16.0);
        let galley = ui.painter().layout_no_wrap(label.to_string(), font, fg);
        let icon_w = if icon.is_some() { 22.0 } else { 0.0 };
        let total_w = icon_w + galley.size().x;
        let start_x = rect.center().x - total_w * 0.5;
        if let Some(ik) = icon {
            let ir = Rect::from_center_size(
                Pos2::new(start_x + 8.0, rect.center().y),
                Vec2::splat(16.0),
            );
            paint_icon(ui.painter(), ir, ik, fg);
        }
        ui.painter().galley(
            Pos2::new(start_x + icon_w, rect.center().y - galley.size().y * 0.5),
            galley,
            fg,
        );
    }
    resp
}

/// iOS frosted capsule chip (`>= 44pt` touch hitbox, `36pt` visual height).
pub fn ios_filter_chip(
    ui: &mut Ui,
    label: &str,
    selected: bool,
    pal: &ResolvedPalette,
) -> Response {
    let font = egui::FontId::proportional(14.5);
    let fg = if selected { pal.on_accent } else { pal.text };
    let galley = ui.painter().layout_no_wrap(label.to_string(), font, fg);
    let pill_w = (galley.size().x + 28.0).max(56.0);
    let (hit_rect, resp) = ui.allocate_exact_size(Vec2::new(pill_w, 44.0), Sense::click());
    if ui.is_rect_visible(hit_rect) {
        let vis = Rect::from_center_size(hit_rect.center(), Vec2::new(pill_w, 36.0));
        let fill = if selected {
            pal.accent
        } else if resp.hovered() {
            pal.fill_tertiary.gamma_multiply(1.3)
        } else {
            pal.fill_tertiary
        };
        ui.painter().rect_filled(vis, CornerRadius::same(18), fill);
        ui.painter().galley(
            Pos2::new(
                vis.center().x - galley.size().x * 0.5,
                vis.center().y - galley.size().y * 0.5,
            ),
            galley,
            fg,
        );
    }
    resp
}

/// Authentic iOS 51x31 toggle switch inside a 56x44pt accessible hit area.
pub fn ios_switch(ui: &mut Ui, value: &mut bool, pal: &ResolvedPalette) -> Response {
    let (hit_rect, resp) = ui.allocate_exact_size(Vec2::new(56.0, 44.0), Sense::click());
    if resp.clicked() {
        *value = !*value;
    }
    if ui.is_rect_visible(hit_rect) {
        let pill = Rect::from_center_size(hit_rect.center(), Vec2::new(51.0, 31.0));
        let track_col = if *value {
            pal.switch_on
        } else if pal.dark {
            Color32::from_rgba_unmultiplied(120, 120, 128, 92)
        } else {
            Color32::from_rgba_unmultiplied(120, 120, 128, 46)
        };
        ui.painter().rect_filled(pill, CornerRadius::same(16), track_col);

        let thumb_r = 13.5;
        let cx = if *value {
            pill.right() - 2.0 - thumb_r
        } else {
            pill.left() + 2.0 + thumb_r
        };
        let center = Pos2::new(cx, pill.center().y);
        ui.painter().circle_filled(
            center + Vec2::new(0.0, 1.5),
            thumb_r,
            Color32::from_black_alpha(52),
        );
        ui.painter().circle_filled(center, thumb_r, Color32::WHITE);
    }
    resp
}

/// iOS `UISegmentedControl` pill tray (returns index if user clicked a segment).
pub fn ios_segmented(
    ui: &mut Ui,
    selected: usize,
    labels: &[&str],
    pal: &ResolvedPalette,
) -> Option<usize> {
    if labels.is_empty() {
        return None;
    }
    let w = ui.available_width().max(180.0);
    let (hit_rect, _) = ui.allocate_exact_size(Vec2::new(w, 44.0), Sense::hover());
    let tray = Rect::from_center_size(hit_rect.center(), Vec2::new(w, 36.0));
    let mut clicked_idx = None;
    if ui.is_rect_visible(tray) {
        ui.painter().rect_filled(tray, CornerRadius::same(10), pal.fill_tertiary);
        let seg_w = (tray.width() - 4.0) / labels.len() as f32;
        for (i, lbl) in labels.iter().enumerate() {
            let r = Rect::from_min_max(
                Pos2::new(tray.left() + 2.0 + i as f32 * seg_w, tray.top() + 2.0),
                Pos2::new(tray.left() + 2.0 + (i + 1) as f32 * seg_w, tray.bottom() - 2.0),
            );
            let hit_seg = Rect::from_min_max(
                Pos2::new(r.left(), hit_rect.top()),
                Pos2::new(r.right(), hit_rect.bottom()),
            );
            let resp = ui.interact(hit_seg, ui.scope_id().with(("seg", i, *lbl)), Sense::click());
            let is_sel = i == selected;
            if is_sel {
                let active_fill = if pal.dark {
                    Color32::from_rgb(99, 99, 106)
                } else {
                    Color32::WHITE
                };
                ui.painter().rect_filled(r, CornerRadius::same(8), active_fill);
            }
            let font = egui::FontId::proportional(13.5);
            let fg = if is_sel { pal.text } else { pal.text_dim };
            let galley = ui.painter().layout_no_wrap((*lbl).to_string(), font, fg);
            ui.painter().galley(
                Pos2::new(
                    r.center().x - galley.size().x * 0.5,
                    r.center().y - galley.size().y * 0.5,
                ),
                galley,
                fg,
            );
            if resp.clicked() {
                clicked_idx = Some(i);
            }
        }
    }
    clicked_idx
}

/// iOS inset grouped container card (`UITableViewStyle.insetGrouped`).
pub fn ios_group_card(
    ui: &mut Ui,
    pal: &ResolvedPalette,
    add_contents: impl FnOnce(&mut Ui),
) {
    egui::Frame::NONE
        .fill(pal.surface_grouped)
        .corner_radius(CornerRadius::same(14))
        .stroke(Stroke::new(0.6, pal.separator))
        .inner_margin(egui::Margin::symmetric(14, 6))
        .show(ui, add_contents);
}

pub fn ios_separator(ui: &mut Ui, left_inset: f32, pal: &ResolvedPalette) {
    let w = ui.available_width();
    let (r, _) = ui.allocate_exact_size(Vec2::new(w, 1.0), Sense::hover());
    if ui.is_rect_visible(r) {
        ui.painter().line_segment(
            [
                Pos2::new((r.left() + left_inset).min(r.right()), r.center().y),
                Pos2::new(r.right(), r.center().y),
            ],
            Stroke::new(0.7, pal.separator),
        );
    }
}

/// iOS Apple Music Library / Settings navigation list row with colored icon badge & chevron.
pub fn ios_nav_row(
    ui: &mut Ui,
    icon: IconKind,
    badge_bg: Color32,
    title: &str,
    trailing_value: Option<&str>,
    pal: &ResolvedPalette,
) -> Response {
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 52.0), Sense::click());
    if ui.is_rect_visible(rect) {
        if resp.hovered() || resp.is_pointer_button_down_on() {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(8), pal.fill_tertiary);
        }
        let icon_box = Rect::from_center_size(
            Pos2::new(rect.left() + 18.0, rect.center().y),
            Vec2::splat(30.0),
        );
        ui.painter().rect_filled(icon_box, CornerRadius::same(7), badge_bg);
        paint_icon(
            ui.painter(),
            Rect::from_center_size(icon_box.center(), Vec2::splat(17.0)),
            icon,
            contrast_on(badge_bg),
        );

        let title_font = egui::FontId::proportional(16.0);
        let title_galley = ui
            .painter()
            .layout_no_wrap(title.to_string(), title_font, pal.text);
        ui.painter().galley(
            Pos2::new(
                icon_box.right() + 12.0,
                rect.center().y - title_galley.size().y * 0.5,
            ),
            title_galley,
            pal.text,
        );

        let chev = Rect::from_center_size(
            Pos2::new(rect.right() - 10.0, rect.center().y),
            Vec2::splat(14.0),
        );
        paint_icon(ui.painter(), chev, IconKind::ChevronRight, pal.text_tertiary);

        if let Some(val) = trailing_value {
            let vf = egui::FontId::proportional(14.5);
            let vg = ui.painter().layout_no_wrap(val.to_string(), vf, pal.text_dim);
            ui.painter().galley(
                Pos2::new(
                    chev.left() - 6.0 - vg.size().x,
                    rect.center().y - vg.size().y * 0.5,
                ),
                vg,
                pal.text_dim,
            );
        }
    }
    resp
}

/// iOS preference toggle row inside an `ios_group_card` (`50pt+` height, left-aligned wrapping label + `51x31` switch).
pub fn ios_toggle_row(
    ui: &mut Ui,
    label: &str,
    value: &mut bool,
    pal: &ResolvedPalette,
) -> bool {
    let mut changed = false;
    let w = ui.available_width();
    let tw = (w - 70.0).max(90.0);
    let galley = ui.painter().layout(
        label.to_string(),
        egui::FontId::proportional(15.5),
        pal.text,
        tw,
    );
    let row_h = (galley.size().y + 20.0).max(50.0);
    let (row_r, _) = ui.allocate_exact_size(Vec2::new(w, row_h), Sense::hover());
    if ui.is_rect_visible(row_r) {
        let txt_pos = Pos2::new(row_r.left() + 2.0, row_r.center().y - galley.size().y * 0.5);
        ui.painter().galley(txt_pos, galley, pal.text);
    }
    let switch_r = Rect::from_min_max(
        Pos2::new(row_r.right() - 60.0, row_r.center().y - 22.0),
        Pos2::new(row_r.right(), row_r.center().y + 22.0),
    );
    ui.scope_builder(egui::UiBuilder::new().max_rect(switch_r), |ui| {
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ios_switch(ui, value, pal).changed() {
                changed = true;
            }
        });
    });
    changed
}

/// Native iOS continuous slider (`44pt` touch hit target, `5pt` accent track, `24pt` solid white circle thumb).
pub fn ios_slider(
    ui: &mut Ui,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    width: f32,
    pal: &ResolvedPalette,
) -> Response {
    let min = *range.start();
    let max = *range.end();
    let w = width.max(64.0);
    let (rect, mut resp) = ui.allocate_exact_size(Vec2::new(w, 40.0), Sense::click_and_drag());

    if (resp.dragged() || resp.clicked())
        && let Some(pos) = resp.interact_pointer_pos()
    {
        let pad = 12.0;
        let usable = (rect.width() - pad * 2.0).max(1.0);
        let frac = ((pos.x - (rect.left() + pad)) / usable).clamp(0.0, 1.0);
        let new_val = min + frac * (max - min);
        if (*value - new_val).abs() > 1e-5 {
            *value = new_val;
            resp.mark_changed();
        }
    }

    if ui.is_rect_visible(rect) {
        let denom = if (max - min).abs() > 1e-6 { max - min } else { 1.0 };
        let frac = ((*value - min) / denom).clamp(0.0, 1.0);
        let pad = 12.0;
        let track_l = rect.left() + pad;
        let track_r = (rect.right() - pad).max(track_l + 4.0);
        let bar = Rect::from_min_max(
            Pos2::new(track_l, rect.center().y - 2.5),
            Pos2::new(track_r, rect.center().y + 2.5),
        );
        ui.painter().rect_filled(bar, CornerRadius::same(3), pal.fill_tertiary);

        let knob_x = track_l + (track_r - track_l) * frac;
        let fill_bar = Rect::from_min_max(bar.min, Pos2::new(knob_x, bar.bottom()));
        ui.painter().rect_filled(fill_bar, CornerRadius::same(3), pal.accent);

        let knob_c = Pos2::new(knob_x, rect.center().y);
        let rad = if resp.dragged() || resp.is_pointer_button_down_on() {
            13.0
        } else {
            11.5
        };
        ui.painter().circle_filled(
            knob_c + Vec2::new(0.0, 1.5),
            rad + 0.5,
            Color32::from_black_alpha(if pal.dark { 95 } else { 42 }),
        );
        ui.painter().circle_filled(knob_c, rad, Color32::WHITE);
        ui.painter()
            .circle_stroke(knob_c, rad, Stroke::new(0.5, pal.separator));
    }
    resp
}

/// iOS Text Field with vertically centered text, Android GameTextInput focus sync, Clear button, & Submit.
/// Returns `true` if submitted (Enter / Search button).
pub fn ios_text_field(
    ui: &mut Ui,
    ctrl: &mut AppController,
    ctx: &egui::Context,
    field: ActiveTextField,
    hint: &str,
    ime_search: bool,
    multiline: bool,
    pal: &ResolvedPalette,
) -> bool {
    let mut submitted = false;
    let active = ctrl.focused_field == Some(field);
    let has_text = !ctrl.field_text(field).is_empty();
    let border = if active {
        Stroke::new(1.5, pal.accent)
    } else {
        Stroke::new(0.6, pal.separator)
    };

    let row_h = if multiline { 92.0 } else { 44.0 };
    let total_w = ui.available_width();
    let (pill_r, pill_resp) = ui.allocate_exact_size(Vec2::new(total_w, row_h), Sense::click());
    if ui.is_rect_visible(pill_r) {
        ui.painter().rect_filled(pill_r, CornerRadius::same(12), pal.fill_tertiary);
        ui.painter()
            .rect_stroke(pill_r, CornerRadius::same(12), border, egui::StrokeKind::Inside);
    }

    let inner_r = pill_r.shrink2(Vec2::new(12.0, if multiline { 8.0 } else { 4.0 }));
    let mut te_id_opt = None;
    ui.scope_builder(egui::UiBuilder::new().max_rect(inner_r), |ui| {
        if !multiline {
            // Keep singleline TextEdit intrinsic height compact so Layout::Center centers it vertically.
            ui.spacing_mut().interact_size.y = 22.0;
        }
        let align_y = if multiline { Align::Min } else { Align::Center };
        ui.with_layout(Layout::left_to_right(align_y), |ui| {
            if ime_search && !multiline {
                let (ir, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                paint_icon(ui.painter(), ir, IconKind::Search, pal.text_dim);
                ui.add_space(4.0);
            }
            let clear_reserve = if has_text && !multiline { 38.0 } else { 0.0 };
            let input_w = (ui.available_width() - clear_reserve).max(90.0);
            let te_id = ui.scope_id().with(("ios_field", field));
            te_id_opt = Some(te_id);
            let txt_mut = ctrl.field_text_mut(field);
            let te = if multiline {
                egui::TextEdit::multiline(txt_mut)
                    .id(te_id)
                    .hint_text(hint)
                    .desired_rows(3)
                    .desired_width(input_w)
                    .frame(egui::Frame::NONE)
            } else {
                egui::TextEdit::singleline(txt_mut)
                    .id(te_id)
                    .hint_text(hint)
                    .desired_width(input_w)
                    .margin(egui::Margin::symmetric(0, 2))
                    .frame(egui::Frame::NONE)
            };
            let resp = ui.add(te);
            if resp.clicked() || resp.gained_focus() {
                ctrl.focus_soft_field(field, resp.id);
            }
            if !multiline && resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                ctrl.bridge.set_soft_keyboard(false);
                submitted = true;
            }
            if has_text && !multiline {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let (cr, cresp) = ui.allocate_exact_size(Vec2::new(34.0, 34.0), Sense::click());
                    if ui.is_rect_visible(cr) {
                        ui.painter().circle_filled(
                            cr.center(),
                            10.0,
                            pal.text_tertiary.gamma_multiply(0.55),
                        );
                        paint_icon(
                            ui.painter(),
                            Rect::from_center_size(cr.center(), Vec2::splat(11.0)),
                            IconKind::Close,
                            Color32::WHITE,
                        );
                    }
                    if cresp.clicked() {
                        ctrl.clear_soft_field(field, ctx);
                        ctrl.bridge.haptic_feedback();
                    }
                });
            }
        });
    });

    if pill_resp.clicked()
        && let Some(te_id) = te_id_opt
    {
        ctx.memory_mut(|m| m.request_focus(te_id));
        ctrl.focus_soft_field(field, te_id);
    }

    submitted
}

pub fn artwork_box(
    ui: &mut Ui,
    ctrl: &mut AppController,
    ctx: &egui::Context,
    url: Option<&str>,
    size: Vec2,
    radius: f32,
    pal: &ResolvedPalette,
) -> Rect {
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    if !ui.is_rect_visible(rect) {
        return rect;
    }
    let cr = CornerRadius::same(radius.round().clamp(2.0, 120.0) as u8);
    if let Some(u) = url
        && let Some(tex) = ctrl.request_image(ctx, u)
    {
        Image::new(&tex)
            .corner_radius(cr)
            .fit_to_exact_size(size)
            .paint_at(ui, rect);
        return rect;
    }
    ui.painter().rect_filled(rect, cr, pal.surface_grouped);
    paint_icon(
        ui.painter(),
        Rect::from_center_size(rect.center(), size * 0.40),
        IconKind::Song,
        pal.text_tertiary,
    );
    rect
}

/// Borderless Apple Music style card: rounded artwork with soft drop shadow + crisp 2-line caption below.
pub fn media_card(
    ui: &mut Ui,
    ctrl: &mut AppController,
    ctx: &egui::Context,
    card: &BrowseCard,
    card_w: f32,
    pal: &ResolvedPalette,
) -> Response {
    let is_artist = card.page_type.as_deref() == Some("MUSIC_PAGE_TYPE_ARTIST");
    let img_h = card_w;
    let total_h = img_h + 52.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(card_w, total_h), Sense::click());
    if !ui.is_rect_visible(rect) {
        return resp;
    }

    let art_rect = Rect::from_min_size(rect.min, Vec2::splat(card_w));
    let cr_val = if is_artist {
        (card_w * 0.5).clamp(12.0, 120.0) as u8
    } else {
        12
    };
    let art_cr = CornerRadius::same(cr_val);

    // Subtle soft ambient shadow below artwork
    ui.painter().rect_filled(
        art_rect.translate(Vec2::new(0.0, 4.0)),
        art_cr,
        Color32::from_black_alpha(if pal.dark { 75 } else { 32 }),
    );

    if let Some(ref u) = card.thumbnail_url
        && let Some(tex) = ctrl.request_image(ctx, u)
    {
        Image::new(&tex)
            .corner_radius(art_cr)
            .fit_to_exact_size(art_rect.size())
            .paint_at(ui, art_rect);
    } else {
        ui.painter().rect_filled(art_rect, art_cr, pal.surface_grouped);
        paint_icon(
            ui.painter(),
            Rect::from_center_size(art_rect.center(), Vec2::splat(36.0)),
            IconKind::Song,
            pal.text_tertiary,
        );
    }

    // Touch feedback press dimming on artwork
    if resp.is_pointer_button_down_on() {
        ui.painter().rect_filled(art_rect, art_cr, Color32::from_black_alpha(48));
    } else if resp.hovered() {
        let play_c = art_rect.right_bottom() - Vec2::splat(20.0);
        ui.painter().circle_filled(play_c, 16.0, pal.accent);
        paint_icon(
            ui.painter(),
            Rect::from_center_size(play_c, Vec2::splat(16.0)),
            IconKind::Play,
            pal.on_accent,
        );
    }

    let text_rect = Rect::from_min_max(
        Pos2::new(rect.left() + 2.0, art_rect.bottom() + 8.0),
        Pos2::new(rect.right() - 2.0, rect.bottom()),
    );
    ui.scope_builder(egui::UiBuilder::new().max_rect(text_rect), |ui| {
        ui.with_layout(Layout::top_down(if is_artist { Align::Center } else { Align::Min }), |ui| {
            let title_clean = crate::fonts::sanitize_display_text(&card.title);
            ui.add(
                egui::Label::new(
                    RichText::new(title_clean)
                        .strong()
                        .size(14.5)
                        .color(pal.text),
                )
                .truncate(),
            );
            if !card.subtitle.is_empty() {
                let sub_clean = crate::fonts::sanitize_display_text(&card.subtitle);
                ui.add(
                    egui::Label::new(RichText::new(sub_clean).size(13.0).color(pal.text_dim))
                        .truncate(),
                );
            }
        });
    });
    resp
}

pub enum TrackRowAction {
    None,
    Play,
    Download,
    AddNext,
    MoreMenu,
}

/// iOS Apple Music Track Row (`64pt` tall on mobile, `>= 44x44pt` action target, inset divider).
pub fn track_row(
    ui: &mut Ui,
    ctrl: &mut AppController,
    ctx: &egui::Context,
    track: &Track,
    index: usize,
    is_current: bool,
    mobile: bool,
    pal: &ResolvedPalette,
) -> TrackRowAction {
    let mut action = TrackRowAction::None;
    let row_h = if mobile { 64.0 } else { 56.0 };
    let desired = Vec2::new(ui.available_width(), row_h);
    let (rect, _) = ui.allocate_exact_size(desired, Sense::hover());
    if !ui.is_rect_visible(rect) {
        return action;
    }

    // Separate left Play touch zone from right action button(s) so clicks never collide.
    let actions_w = if mobile { 48.0 } else { 88.0 };
    let play_rect = Rect::from_min_max(
        rect.min,
        Pos2::new((rect.right() - actions_w).max(rect.left() + 60.0), rect.bottom()),
    );
    let resp = ui.interact(
        play_rect,
        ui.scope_id().with(("tr_play", &track.video_id, index)),
        Sense::click(),
    );

    let cr = CornerRadius::same(10);
    if is_current {
        ui.painter()
            .rect_filled(rect, cr, pal.accent.gamma_multiply(0.14));
    } else if resp.is_pointer_button_down_on() {
        ui.painter().rect_filled(rect, cr, pal.fill_tertiary);
    } else if resp.hovered() {
        ui.painter()
            .rect_filled(rect, cr, pal.fill_tertiary.gamma_multiply(0.65));
    }
    if resp.clicked() {
        action = TrackRowAction::Play;
    } else if resp.secondary_clicked() {
        action = TrackRowAction::MoreMenu;
    }

    ui.scope_builder(
        egui::UiBuilder::new().max_rect(rect.shrink2(Vec2::new(8.0, 6.0))),
        |ui| {
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                if !mobile {
                    ui.add_sized(
                        Vec2::new(26.0, 20.0),
                        egui::Label::new(
                            RichText::new(format!("{}", index + 1))
                                .size(13.0)
                                .color(if is_current { pal.accent } else { pal.text_tertiary }),
                        ),
                    );
                }
                let art_side = row_h - 16.0;
                let art_r = artwork_box(
                    ui,
                    ctrl,
                    ctx,
                    track.thumbnail_url.as_deref(),
                    Vec2::splat(art_side),
                    8.0,
                    pal,
                );
                if is_current {
                    ui.painter().rect_filled(
                        art_r,
                        CornerRadius::same(8),
                        Color32::from_black_alpha(115),
                    );
                    paint_icon(
                        ui.painter(),
                        Rect::from_center_size(art_r.center(), Vec2::splat(18.0)),
                        IconKind::Eq,
                        pal.accent,
                    );
                }
                ui.add_space(10.0);

                let right_reserve = if mobile { 92.0 } else { 150.0 };
                let title_w = (ui.available_width() - right_reserve).max(90.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(title_w, row_h - 14.0),
                    Layout::top_down(Align::Min),
                    |ui| {
                        let t_col = if is_current { pal.accent } else { pal.text };
                        let t_clean = crate::fonts::sanitize_display_text(&track.title);
                        ui.add(
                            egui::Label::new(
                                RichText::new(t_clean).size(15.5).strong().color(t_col),
                            )
                            .truncate(),
                        );
                        let artist = crate::fonts::sanitize_display_text(&track.artist_display());
                        let sub = if track.explicit {
                            format!("[E]  {artist}")
                        } else {
                            artist
                        };
                        ui.add(
                            egui::Label::new(RichText::new(sub).size(13.0).color(pal.text_dim))
                                .truncate(),
                        );
                    },
                );

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if vector_icon_button(ui, 44.0, IconKind::More, pal.text_dim, Some(pal.fill_tertiary), "More options")
                        .clicked()
                    {
                        action = TrackRowAction::MoreMenu;
                    }
                    if !mobile
                        && vector_icon_button(ui, 36.0, IconKind::Download, pal.text_dim, Some(pal.fill_tertiary), "Download")
                            .clicked()
                    {
                        action = TrackRowAction::Download;
                    }
                    if let Some(d) = track.duration_ms {
                        ui.label(
                            RichText::new(format_duration_ms(d))
                                .size(13.0)
                                .color(pal.text_tertiary),
                        );
                    }
                });
            });
        },
    );

    action
}

/// Interactive iOS timeline scrubbar with generous 44pt vertical touch target, dynamic expansion, SponsorBlock & A-B markers.
pub fn seek_slider(
    ui: &mut Ui,
    pos_ms: u64,
    dur_ms: u64,
    segments: &[SponsorSegment],
    a_ms: Option<u64>,
    b_ms: Option<u64>,
    pal: &ResolvedPalette,
) -> Option<u64> {
    let w = ui.available_width().max(80.0);
    let h = 44.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, h), Sense::click_and_drag());
    let active = resp.hovered() || resp.dragged() || resp.is_pointer_button_down_on();
    let track_h = if active { 8.5 } else { 5.5 };
    let bar = Rect::from_center_size(rect.center(), Vec2::new(w, track_h));
    let dur = dur_ms.max(1) as f32;
    let frac = (pos_ms as f32 / dur).clamp(0.0, 1.0);

    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        painter.rect_filled(bar, CornerRadius::same(5), pal.fill_tertiary);

        for seg in segments {
            let x0 = bar.left() + ((seg.start_secs as f32 * 1000.0) / dur).clamp(0.0, 1.0) * bar.width();
            let x1 = bar.left() + ((seg.end_secs as f32 * 1000.0) / dur).clamp(0.0, 1.0) * bar.width();
            if x1 > x0 {
                painter.rect_filled(
                    Rect::from_min_max(Pos2::new(x0, bar.top()), Pos2::new(x1, bar.bottom())),
                    CornerRadius::same(3),
                    Color32::from_rgb(52, 199, 89),
                );
            }
        }

        let fill_w = (bar.width() * frac).max(if frac > 0.0 { 4.0 } else { 0.0 });
        let fill = Rect::from_min_max(bar.min, Pos2::new(bar.left() + fill_w, bar.bottom()));
        let fill_col = if active { Color32::WHITE } else { Color32::from_rgba_unmultiplied(245, 245, 250, 225) };
        painter.rect_filled(fill, CornerRadius::same(5), if pal.dark { fill_col } else { pal.accent });

        for (opt, col) in [
            (a_ms, Color32::from_rgb(255, 214, 10)),
            (b_ms, Color32::from_rgb(100, 210, 255)),
        ] {
            if let Some(m) = opt {
                let x = bar.left() + ((m as f32) / dur).clamp(0.0, 1.0) * bar.width();
                painter.line_segment(
                    [Pos2::new(x, bar.top() - 5.0), Pos2::new(x, bar.bottom() + 5.0)],
                    Stroke::new(2.5, col),
                );
            }
        }

        if active {
            let knob = Pos2::new(fill.right(), bar.center().y);
            painter.circle_filled(knob, 8.5, Color32::WHITE);
            painter.circle_stroke(knob, 8.5, Stroke::new(2.0, pal.accent));
        }
    }

    if (resp.clicked() || resp.dragged())
        && let Some(pointer) = resp.interact_pointer_pos()
    {
        let p_frac = ((pointer.x - bar.left()) / bar.width()).clamp(0.0, 1.0);
        return Some((p_frac * dur) as u64);
    }
    None
}

/// Plots the combined 10-band biquad frequency magnitude curve across 20 Hz..20 kHz in an iOS card.
pub fn eq_response_plot(ui: &mut Ui, gains_db: &[f32; 10], pal: &ResolvedPalette) {
    let w = ui.available_width().max(180.0);
    let h = 116.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(14), pal.surface_grouped);
    painter.rect_stroke(
        rect,
        CornerRadius::same(14),
        Stroke::new(0.7, pal.separator),
        egui::StrokeKind::Inside,
    );

    let mid_y = rect.center().y;
    painter.line_segment(
        [Pos2::new(rect.left() + 10.0, mid_y), Pos2::new(rect.right() - 10.0, mid_y)],
        Stroke::new(1.0, pal.separator),
    );
    for tick in [0.2f32, 0.4, 0.6, 0.8] {
        let tx = rect.left() + 10.0 + tick * (rect.width() - 20.0);
        painter.line_segment(
            [Pos2::new(tx, rect.top() + 8.0), Pos2::new(tx, rect.bottom() - 8.0)],
            Stroke::new(0.6, pal.separator),
        );
    }

    let steps = 72usize;
    let mut pts = Vec::with_capacity(steps);
    for i in 0..steps {
        let frac = i as f32 / (steps - 1) as f32;
        let freq = 20.0 * (20_000.0f32 / 20.0).powf(frac);

        let mut total_db = 0.0f32;
        for bi in 0..10 {
            if gains_db[bi].abs() < 0.05 {
                continue;
            }
            let ratio = (freq / EQ_FREQUENCIES_HZ[bi]).ln() / std::f32::consts::LN_2;
            let weight = (-ratio * ratio * 1.4).exp();
            total_db += gains_db[bi] * weight;
        }

        let x = rect.left() + 10.0 + frac * (rect.width() - 20.0);
        let y = (mid_y - (total_db.clamp(-14.0, 14.0) / 14.0) * (h * 0.40))
            .clamp(rect.top() + 8.0, rect.bottom() - 8.0);
        pts.push(Pos2::new(x, y));
    }
    painter.add(egui::Shape::line(pts.clone(), Stroke::new(5.5, pal.accent.gamma_multiply(0.24))));
    painter.add(egui::Shape::line(pts, Stroke::new(2.4, pal.accent)));
}
