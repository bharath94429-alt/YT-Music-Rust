use crate::bridge::LoginKind;
use crate::fonts::FONT_NAMES;
use crate::icons::{
    ICON_CLASSIC_PNG, ICON_DUET_PNG, ICON_FLUENT_PNG, ICON_GEAR_PNG, ICON_KAWARP_PNG,
    ICON_LYRICS_PNG, ICON_OFFICIAL_PNG, ICON_SMILERING_PNG, ICON_VINYL_PNG, ICON_WAVE_PNG,
    IconKind,
};
use crate::state::{ActiveSheet, ActiveTextField, AppController, Route};
use crate::ui::theme_apply::ResolvedPalette;
use crate::ui::widgets::{
    artwork_box, eq_response_plot, format_duration_ms, ios_circle_button, ios_cta_button,
    ios_filter_chip, ios_group_card, ios_nav_row, ios_segmented, ios_separator, ios_slider,
    ios_text_field, ios_toggle_row,
};
use egui::{
    Align, Color32, ColorImage, CornerRadius, Image, Layout, Pos2, Rect, RichText, ScrollArea,
    Sense, Stroke, TextureOptions, Ui, Vec2,
};
use ytm_core::audio::{EQ_FREQUENCIES_HZ, eq_preset_gains};
use ytm_core::i18n::LOCALES;
use ytm_core::settings::{
    AppearanceMode, CrossfadeStyle, CrossfeedStrength, DownloadFormat, EqPreset, FileLyricsMode,
    NormalizationMode, ReverbRoom, Settings,
};
use ytm_core::theme::builtin_themes;
use ytm_core::transfer::TransferMatchStatus;

pub fn render_active_sheet(
    ctrl: &mut AppController,
    ctx: &egui::Context,
    mobile: bool,
    bottom_inset: f32,
    now: f64,
    pal: &ResolvedPalette,
) {
    if ctrl.active_sheet == ActiveSheet::None {
        return;
    }

    let title = match ctrl.active_sheet {
        ActiveSheet::Equalizer => ctrl.i18n.t("settings-equalizer"),
        ActiveSheet::SpeedEffects => ctrl.i18n.t("settings-playback-speed"),
        ActiveSheet::Recognize => "Recognize Song".into(),
        ActiveSheet::Jam => "Jam Together".into(),
        ActiveSheet::Transfer => ctrl.i18n.t("transfer-title"),
        ActiveSheet::LoginCookie => ctrl.i18n.t("nav-sign-in"),
        ActiveSheet::Account => ctrl.i18n.t("settings-account"),
        ActiveSheet::Speakers => "Local Speakers (Cast / AirPlay)".into(),
        ActiveSheet::CommandPalette => "Command Palette".into(),
        ActiveSheet::TrackActions => ctrl
            .context_track
            .as_ref()
            .map(|(t, _, _)| t.title.clone())
            .unwrap_or_else(|| "Track Actions".into()),
        ActiveSheet::None => return,
    };

    let screen = ctx.content_rect();
    let anim = ctrl.sheet_anim.clamp(0.05, 1.0);
    let mut close_requested = false;

    // 1. Dimmed Modal Scrim (tap outside sheet to dismiss)
    egui::Area::new(egui::Id::unique("ios_sheet_scrim"))
        .order(egui::Order::Middle)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (sr, sresp) = ui.allocate_exact_size(screen.size(), Sense::click());
            let scrim_alpha = (145.0 * anim) as u8;
            ui.painter()
                .rect_filled(sr, CornerRadius::ZERO, Color32::from_black_alpha(scrim_alpha));
            if sresp.clicked() {
                close_requested = true;
            }
        });

    // 2. Bottom Sheet Container (mobile: full-width bottom-up sheet; desktop: centered modal card)
    let sheet_w = if mobile { screen.width() } else { 540.0_f32.min(screen.width() - 32.0) };
    let max_sheet_h = if mobile {
        let ratio = if ctrl.active_sheet == ActiveSheet::TrackActions { 0.72 } else { 0.80 };
        (screen.height() * ratio).clamp(340.0, screen.height() - 56.0)
    } else {
        (screen.height() * 0.82).clamp(380.0, 680.0)
    };

    let slide_y = (1.0 - anim) * max_sheet_h * 0.35;
    let sheet_rect = if mobile {
        Rect::from_min_max(
            Pos2::new(screen.left(), screen.bottom() - max_sheet_h + slide_y),
            Pos2::new(screen.right(), screen.bottom() + slide_y),
        )
    } else {
        Rect::from_center_size(screen.center() + Vec2::new(0.0, slide_y), Vec2::new(sheet_w, max_sheet_h))
    };

    let cr = if mobile {
        CornerRadius {
            nw: 24,
            ne: 24,
            sw: 0,
            se: 0,
        }
    } else {
        CornerRadius::same(20)
    };

    egui::Area::new(egui::Id::unique("ios_sheet_panel"))
        .order(egui::Order::Foreground)
        .fixed_pos(sheet_rect.min)
        .show(ctx, |ui| {
            ui.set_min_size(sheet_rect.size());
            ui.set_max_size(sheet_rect.size());
            let r = ui.available_rect_before_wrap();
            ui.painter().rect_filled(r, cr, pal.surface_elevated);
            ui.painter().rect_stroke(r, cr, Stroke::new(0.7, pal.separator), egui::StrokeKind::Inside);

            // Top Grabber Handle (swipe down to dismiss)
            let (grab_r, grab_resp) = ui.allocate_exact_size(Vec2::new(sheet_w, 20.0), Sense::click_and_drag());
            if ui.is_rect_visible(grab_r) {
                ui.painter().rect_filled(
                    Rect::from_center_size(grab_r.center(), Vec2::new(40.0, 5.0)),
                    CornerRadius::same(3),
                    pal.text_tertiary.gamma_multiply(0.8),
                );
            }
            if grab_resp.drag_stopped() && grab_resp.drag_delta().y > 24.0 {
                close_requested = true;
            }

            // Navigation Header Bar
            let hdr_r = Rect::from_min_size(ui.cursor().min, Vec2::new(sheet_w, 46.0));
            ui.scope_builder(egui::UiBuilder::new().max_rect(hdr_r.shrink2(Vec2::new(14.0, 0.0))), |ui| {
                ui.horizontal(|ui| {
                    let clean_title = crate::fonts::sanitize_display_text(&title);
                    let title_w = (ui.available_width() - 54.0).max(120.0);
                    ui.allocate_ui_with_layout(Vec2::new(title_w, 44.0), Layout::left_to_right(Align::Center), |ui| {
                        ui.add(
                            egui::Label::new(RichText::new(clean_title).size(18.0).strong().color(pal.text))
                                .truncate(),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ios_circle_button(ui, 44.0, IconKind::Close, pal.text, pal.fill_tertiary, "Close")
                            .clicked()
                        {
                            close_requested = true;
                        }
                    });
                });
            });
            ui.allocate_exact_size(Vec2::new(sheet_w, 46.0), Sense::hover());
            ios_separator(ui, 0.0, pal);

            let body_h = (sheet_rect.height() - 72.0 - if mobile { bottom_inset } else { 8.0 }).max(140.0);
            let body_r = Rect::from_min_size(
                Pos2::new(sheet_rect.left() + 16.0, ui.cursor().top() + 4.0),
                Vec2::new((sheet_w - 32.0).max(160.0), body_h),
            );
            ui.scope_builder(egui::UiBuilder::new().max_rect(body_r), |ui| {
                ScrollArea::vertical()
                    .id_salt(("sheet_body", ctrl.active_sheet))
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.add_space(6.0);
                        match ctrl.active_sheet {
                            ActiveSheet::Equalizer => {
                                if let Some(next) = ios_segmented(ui, 0, &["Equalizer", "Speed & Reverb"], pal) {
                                    if next == 1 {
                                        ctrl.active_sheet = ActiveSheet::SpeedEffects;
                                    }
                                }
                                ui.add_space(8.0);
                                render_equalizer_sheet(ui, ctrl, pal);
                            }
                            ActiveSheet::SpeedEffects => {
                                if let Some(next) = ios_segmented(ui, 1, &["Equalizer", "Speed & Reverb"], pal) {
                                    if next == 0 {
                                        ctrl.active_sheet = ActiveSheet::Equalizer;
                                    }
                                }
                                ui.add_space(8.0);
                                render_speed_sheet(ui, ctrl, pal);
                            }
                            ActiveSheet::Recognize => render_recognize_sheet(ui, ctrl, pal),
                            ActiveSheet::Jam => render_jam_sheet(ui, ctrl, ctx, pal),
                            ActiveSheet::Transfer => render_transfer_sheet(ui, ctrl, ctx, now, pal),
                            ActiveSheet::LoginCookie => render_login_sheet(ui, ctrl, ctx, now, pal),
                            ActiveSheet::Account => render_account_sheet(ui, ctrl, ctx, now, pal),
                            ActiveSheet::Speakers => render_speakers_sheet(ui, ctrl, pal),
                            ActiveSheet::CommandPalette => render_command_palette(ui, ctrl, ctx, pal),
                            ActiveSheet::TrackActions => {
                                if render_track_actions_sheet(ui, ctrl, ctx, now, pal) {
                                    close_requested = true;
                                }
                            }
                            ActiveSheet::None => {}
                        }
                        ui.add_space(bottom_inset.max(16.0));
                    });
            });
        });

    if close_requested {
        if ctrl.active_sheet == ActiveSheet::Recognize && ctrl.recognizing {
            ctrl.recognizing = false;
            ctrl.bridge.stop_recognition_capture();
        }
        ctrl.active_sheet = ActiveSheet::None;
        ctrl.focused_field = None;
        ctrl.bridge.set_soft_keyboard(false);
    }
}

/// Native iOS Context Menu Action Sheet for any track row or Now Playing `•••` button.
fn render_track_actions_sheet(
    ui: &mut Ui,
    ctrl: &mut AppController,
    ctx: &egui::Context,
    now: f64,
    pal: &ResolvedPalette,
) -> bool {
    let Some((tr, list, idx)) = ctrl.context_track.clone() else {
        return true;
    };

    ios_group_card(ui, pal, |ui| {
        ui.horizontal(|ui| {
            artwork_box(ui, ctrl, ctx, tr.thumbnail_url.as_deref(), Vec2::splat(50.0), 8.0, pal);
            ui.add_space(8.0);
            ui.vertical(|ui| {
                let t = crate::fonts::sanitize_display_text(&tr.title);
                ui.add(egui::Label::new(RichText::new(t).size(16.0).strong().color(pal.text)).truncate());
                let a = crate::fonts::sanitize_display_text(&tr.artist_display());
                ui.add(egui::Label::new(RichText::new(a).size(13.5).color(pal.text_dim)).truncate());
            });
        });
    });
    ui.add_space(10.0);

    let mut close = false;
    ios_group_card(ui, pal, |ui| {
        if ios_nav_row(ui, IconKind::Play, pal.accent, "Play Now", None, pal).clicked() {
            ctrl.bridge.haptic_feedback();
            ctrl.play_tracks(list, idx);
            close = true;
        }
        ios_separator(ui, 44.0, pal);
        if ios_nav_row(ui, IconKind::Next, Color32::from_rgb(10, 132, 255), "Play Next", None, pal).clicked() {
            ctrl.bridge.haptic_feedback();
            ctrl.queue.play_next_track(tr.clone());
            ctrl.push_toast(format!("Queued \"{}\" next", tr.title), false, now);
            close = true;
        }
        ios_separator(ui, 44.0, pal);
        if ios_nav_row(ui, IconKind::Download, Color32::from_rgb(94, 92, 230), "Download Offline", None, pal)
            .clicked()
        {
            ctrl.bridge.haptic_feedback();
            ctrl.download_track(tr.clone());
            close = true;
        }
        if let Some(artist) = tr.artists.first()
            && let Some(ref aid) = artist.browse_id
            && !aid.is_empty()
        {
            ios_separator(ui, 44.0, pal);
            if ios_nav_row(
                ui,
                IconKind::Person,
                Color32::from_rgb(255, 149, 0),
                &format!("Go to {}", artist.name),
                None,
                pal,
            )
            .clicked()
            {
                ctrl.navigate(Route::Artist(aid.clone()));
                close = true;
            }
        }
        ios_separator(ui, 44.0, pal);
        if ios_nav_row(ui, IconKind::Share, Color32::from_rgb(48, 209, 88), "Share Track", None, pal)
            .clicked()
        {
            let url = format!("https://music.youtube.com/watch?v={}", tr.video_id);
            ctrl.bridge.share_url(&tr.title, &url);
            close = true;
        }
    });

    ui.add_space(10.0);
    ios_group_card(ui, pal, |ui| {
        if ios_nav_row(ui, IconKind::Eq, Color32::from_rgb(175, 82, 222), "Equalizer & Sound FX", None, pal)
            .clicked()
        {
            ctrl.active_sheet = ActiveSheet::Equalizer;
        }
        ios_separator(ui, 44.0, pal);
        if ios_nav_row(ui, IconKind::Jam, Color32::from_rgb(48, 176, 199), "Jam Together", None, pal).clicked() {
            ctrl.active_sheet = ActiveSheet::Jam;
        }
        // A-B Loop controls tucked neatly into track options instead of cluttering Now Playing
        if ctrl.queue.current().is_some_and(|c| c.video_id == tr.video_id) {
            ios_separator(ui, 44.0, pal);
            let pos_ms = ctrl.audio.state.position_ms.load(std::sync::atomic::Ordering::Relaxed);
            ui.horizontal_wrapped(|ui| {
                if ios_filter_chip(
                    ui,
                    &format!("Set A ({})", ctrl.queue.ab_loop.a_ms.map(format_duration_ms).unwrap_or_else(|| "--".into())),
                    ctrl.queue.ab_loop.a_ms.is_some(),
                    pal,
                )
                .clicked()
                {
                    ctrl.queue.ab_loop.a_ms = Some(pos_ms);
                }
                if ios_filter_chip(
                    ui,
                    &format!("Set B ({})", ctrl.queue.ab_loop.b_ms.map(format_duration_ms).unwrap_or_else(|| "--".into())),
                    ctrl.queue.ab_loop.b_ms.is_some(),
                    pal,
                )
                .clicked()
                {
                    ctrl.queue.ab_loop.b_ms = Some(pos_ms);
                }
                if (ctrl.queue.ab_loop.a_ms.is_some() || ctrl.queue.ab_loop.b_ms.is_some())
                    && ios_filter_chip(ui, "Clear Loop", false, pal).clicked()
                {
                    ctrl.queue.ab_loop.clear();
                }
            });
        }
    });

    close
}

fn render_equalizer_sheet(ui: &mut Ui, ctrl: &mut AppController, pal: &ResolvedPalette) {
    let mut changed = false;
    ios_group_card(ui, pal, |ui| {
        changed |= ios_toggle_row(ui, &ctrl.i18n.t("settings-equalizer"), &mut ctrl.settings.eq_enabled, pal);
        ios_separator(ui, 0.0, pal);
        changed |= ios_toggle_row(ui, "Prevent clipping", &mut ctrl.settings.eq_prevent_clipping, pal);
    });
    ui.add_space(10.0);

    ScrollArea::horizontal().id_salt("eq_presets_scroll").show(ui, |ui| {
        ui.horizontal(|ui| {
            for (preset, key) in [
                (EqPreset::Flat, "settings-eq-flat"),
                (EqPreset::BassBoost, "settings-eq-bass-boost"),
                (EqPreset::TrebleBoost, "settings-eq-treble-boost"),
                (EqPreset::Vocal, "settings-eq-vocal"),
                (EqPreset::Rock, "settings-eq-rock"),
                (EqPreset::Pop, "settings-eq-pop"),
                (EqPreset::Electronic, "settings-eq-electronic"),
                (EqPreset::Acoustic, "settings-eq-acoustic"),
                (EqPreset::Classical, "settings-eq-classical"),
                (EqPreset::LateNight, "settings-eq-late-night"),
            ] {
                if ios_filter_chip(ui, &ctrl.i18n.t(key), ctrl.settings.eq_preset == preset, pal).clicked() {
                    ctrl.bridge.haptic_feedback();
                    ctrl.settings.eq_preset = preset;
                    ctrl.settings.eq_bands_db = eq_preset_gains(preset);
                    changed = true;
                }
            }
        });
    });

    ui.add_space(8.0);
    eq_response_plot(ui, &ctrl.settings.eq_bands_db, pal);
    ui.add_space(10.0);

    ios_group_card(ui, pal, |ui| {
        for i in 0..10 {
            let freq = EQ_FREQUENCIES_HZ[i];
            let lbl = if freq >= 1000.0 {
                format!("{:.0} kHz", freq / 1000.0)
            } else {
                format!("{freq:.0} Hz")
            };
            ui.horizontal(|ui| {
                let (lr, _) = ui.allocate_exact_size(Vec2::new(56.0, 40.0), Sense::hover());
                ui.painter().text(
                    Pos2::new(lr.left(), lr.center().y),
                    egui::Align2::LEFT_CENTER,
                    lbl,
                    egui::FontId::proportional(14.0),
                    pal.text_dim,
                );
                let slider_w = (ui.available_width() - 64.0).max(80.0);
                if ios_slider(ui, &mut ctrl.settings.eq_bands_db[i], -12.0..=12.0, slider_w, pal)
                    .changed()
                {
                    ctrl.settings.eq_preset = EqPreset::Custom;
                    changed = true;
                }
                let db_txt = format!("{:+.1} dB", ctrl.settings.eq_bands_db[i]);
                let (vr, _) = ui.allocate_exact_size(Vec2::new(56.0, 40.0), Sense::hover());
                ui.painter().text(
                    Pos2::new(vr.right(), vr.center().y),
                    egui::Align2::RIGHT_CENTER,
                    db_txt,
                    egui::FontId::proportional(13.5),
                    pal.text,
                );
            });
            if i + 1 < 10 {
                ios_separator(ui, 0.0, pal);
            }
        }
    });

    if changed {
        ctrl.sync_audio_dsp(None);
        ctrl.mark_settings_dirty();
    }
}

fn render_speed_sheet(ui: &mut Ui, ctrl: &mut AppController, pal: &ResolvedPalette) {
    let mut changed = false;
    ios_group_card(ui, pal, |ui| {
        ui.add_space(4.0);
        ui.label(RichText::new(format!("{}: {:.2}x", ctrl.i18n.t("settings-speed"), ctrl.settings.speed)).size(15.0));
        changed |= ios_slider(ui, &mut ctrl.settings.speed, 0.25..=2.5, ui.available_width(), pal).changed();
        ios_separator(ui, 0.0, pal);
        ui.label(RichText::new(format!("Transpose: {} st", ctrl.settings.transpose_semitones)).size(15.0));
        let mut st_f = ctrl.settings.transpose_semitones as f32;
        if ios_slider(ui, &mut st_f, -12.0..=12.0, ui.available_width(), pal).changed() {
            ctrl.settings.transpose_semitones = st_f.round() as i32;
            changed = true;
        }
        ios_separator(ui, 0.0, pal);
        changed |= ios_toggle_row(ui, "Keep pitch when changing speed", &mut ctrl.settings.keep_pitch, pal);
        ios_separator(ui, 0.0, pal);
        ui.label(RichText::new(format!("{}: {:.0}%", ctrl.i18n.t("settings-reverb"), ctrl.settings.reverb_amount * 100.0)).size(15.0));
        changed |= ios_slider(ui, &mut ctrl.settings.reverb_amount, 0.0..=1.0, ui.available_width(), pal).changed();
    });
    ui.add_space(10.0);

    let room_idx = match ctrl.settings.reverb_room {
        ReverbRoom::Room => 0,
        ReverbRoom::Hall => 1,
        ReverbRoom::BigHall => 2,
    };
    let r_room = ctrl.i18n.t("settings-reverb-room");
    let r_hall = ctrl.i18n.t("settings-reverb-hall");
    let r_big = ctrl.i18n.t("settings-reverb-big-hall");
    if let Some(next) = ios_segmented(ui, room_idx, &[&r_room, &r_hall, &r_big], pal) {
        ctrl.settings.reverb_room = match next {
            0 => ReverbRoom::Room,
            1 => ReverbRoom::Hall,
            _ => ReverbRoom::BigHall,
        };
        changed = true;
    }
    ui.add_space(12.0);
    if ios_cta_button(ui, ui.available_width(), "Reset Speed & Reverb", None, false, pal).clicked() {
        ctrl.settings.speed = 1.0;
        ctrl.settings.transpose_semitones = 0;
        ctrl.settings.reverb_amount = 0.0;
        changed = true;
    }
    if changed {
        ctrl.sync_audio_dsp(None);
        ctrl.mark_settings_dirty();
    }
}

fn render_recognize_sheet(ui: &mut Ui, ctrl: &mut AppController, pal: &ResolvedPalette) {
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 96.0), Sense::hover());
    ui.painter().rect_filled(rect, CornerRadius::same(14), pal.surface_grouped);
    let bar_w = (w - 28.0) / 24.0;
    for (i, &val) in ctrl.recognition_bars.iter().enumerate() {
        let bh = (val * 70.0).max(5.0);
        let x = rect.left() + 14.0 + i as f32 * bar_w;
        let br = Rect::from_min_max(
            Pos2::new(x + 2.0, rect.bottom() - 12.0 - bh),
            Pos2::new(x + bar_w - 2.0, rect.bottom() - 12.0),
        );
        ui.painter().rect_filled(br, CornerRadius::same(4), pal.accent);
    }
    ui.add_space(12.0);

    if !ctrl.recognizing {
        if ios_cta_button(ui, ui.available_width(), "Listen Now", Some(IconKind::Mic), true, pal).clicked() {
            ctrl.start_recognition();
        }
    } else {
        let half = ((ui.available_width() - 12.0) * 0.5).max(100.0);
        ui.horizontal(|ui| {
            if ios_cta_button(ui, half, "Identify Now", None, true, pal).clicked() {
                ctrl.submit_recognition_now();
            }
            ui.add_space(12.0);
            if ios_cta_button(ui, half, &ctrl.i18n.t("recognize-cancel"), None, false, pal).clicked() {
                ctrl.recognizing = false;
                ctrl.bridge.stop_recognition_capture();
            }
        });
    }

    if let Some(ref err) = ctrl.recognition_error {
        ui.add_space(8.0);
        ui.label(RichText::new(err).size(14.5).color(Color32::from_rgb(255, 95, 95)));
    }
    if let Some(ref song) = ctrl.recognized_song.clone() {
        ui.add_space(12.0);
        ios_group_card(ui, pal, |ui| {
            ui.label(RichText::new(&song.title).size(19.0).strong().color(pal.text));
            ui.label(RichText::new(&song.artist).size(15.0).color(pal.text_dim));
            if let Some(ref tr) = song.matched_track {
                ui.add_space(10.0);
                if ios_cta_button(ui, ui.available_width(), "Play Match on YouTube Music", Some(IconKind::Play), true, pal)
                    .clicked()
                {
                    ctrl.play_tracks(vec![tr.clone()], 0);
                    ctrl.active_sheet = ActiveSheet::None;
                }
            }
        });
    }
}

fn render_jam_sheet(
    ui: &mut Ui,
    ctrl: &mut AppController,
    ctx: &egui::Context,
    pal: &ResolvedPalette,
) {
    ios_group_card(ui, pal, |ui| {
        ui.label(RichText::new("Your Display Name").size(13.0).color(pal.text_dim));
        ui.add_space(4.0);
        ios_text_field(ui, ctrl, ctx, ActiveTextField::JamName, "Listener", false, false, pal);
    });
    ui.add_space(12.0);

    if ctrl.jam_state.connected {
        ios_group_card(ui, pal, |ui| {
            ui.label(
                RichText::new(format!("Room Code: {}", ctrl.jam_state.code.as_deref().unwrap_or("")))
                    .size(20.0)
                    .strong()
                    .color(pal.accent),
            );
            ui.label(RichText::new(format!("{} member(s)", ctrl.jam_state.members.len())).color(pal.text_dim));
            for m in &ctrl.jam_state.members {
                ui.label(format!("• {} {}", m.name, if m.is_host { "(Host)" } else { "" }));
            }
        });
    } else {
        if ios_cta_button(ui, ui.available_width(), "Host a Jam Room", Some(IconKind::Jam), true, pal).clicked() {
            ctrl.connect_jam_host(ctrl.jam_name_input.clone());
        }
        ui.add_space(14.0);
        ios_group_card(ui, pal, |ui| {
            ui.label(RichText::new("Join Existing Room Code").size(13.0).color(pal.text_dim));
            ui.add_space(4.0);
            let sub = ios_text_field(ui, ctrl, ctx, ActiveTextField::JamCode, "Enter room code", false, false, pal);
            ui.add_space(8.0);
            if ios_cta_button(ui, ui.available_width(), "Join Jam", None, false, pal).clicked() || sub {
                let code = ctrl.jam_code_input.trim().to_string();
                let name = ctrl.jam_name_input.clone();
                if !code.is_empty() {
                    ctrl.connect_jam_join(code, name);
                }
            }
        });
    }
    if let Some(ref err) = ctrl.jam_state.error {
        ui.add_space(8.0);
        ui.label(RichText::new(err).color(Color32::from_rgb(255, 95, 95)));
    }
}

fn render_transfer_sheet(
    ui: &mut Ui,
    ctrl: &mut AppController,
    ctx: &egui::Context,
    now: f64,
    pal: &ResolvedPalette,
) {
    ui.label(RichText::new(ctrl.i18n.t("transfer-batch-sequence")).size(14.0).color(pal.text_dim));
    ui.add_space(8.0);
    ios_group_card(ui, pal, |ui| {
        ui.label(RichText::new("Spotify Playlist URL").size(13.0).color(pal.text_dim));
        ui.add_space(4.0);
        let sub = ios_text_field(
            ui,
            ctrl,
            ctx,
            ActiveTextField::SpotifyUrl,
            "https://open.spotify.com/playlist/...",
            false,
            false,
            pal,
        );
        ui.add_space(10.0);
        if ios_cta_button(ui, ui.available_width(), "Fetch Playlist", Some(IconKind::Transfer), true, pal).clicked()
            || sub
        {
            ctrl.start_spotify_preview(now);
        }
        if ctrl.bridge.is_android() {
            ui.add_space(8.0);
            if ios_cta_button(ui, ui.available_width(), "Sign in via Spotify WebView", None, false, pal).clicked() {
                ctrl.bridge.open_login_webview(LoginKind::Spotify, Some("https://accounts.spotify.com/"));
            }
        }
    });

    if let Some(ref pl) = ctrl.spotify_preview.clone() {
        ui.add_space(12.0);
        ios_group_card(ui, pal, |ui| {
            ui.label(RichText::new(format!("{} ({} tracks)", pl.name, pl.total)).size(16.0).strong());
            ui.add_space(8.0);
            if ios_cta_button(ui, ui.available_width(), "Match on YouTube Music", None, true, pal).clicked() {
                ctrl.match_spotify_tracks();
            }
        });
    }
    if !ctrl.spotify_matches.is_empty() {
        ui.add_space(10.0);
        let matched_tracks: Vec<ytm_core::model::Track> = ctrl
            .spotify_matches
            .iter()
            .filter_map(|m| {
                m.matched_video_id.as_ref().map(|vid| ytm_core::model::Track {
                    video_id: vid.clone(),
                    title: m.matched_title.clone().unwrap_or_else(|| m.source.title.clone()),
                    artists: vec![ytm_core::model::ArtistRef {
                        name: m.matched_artist.clone().unwrap_or_default(),
                        browse_id: None,
                    }],
                    ..Default::default()
                })
            })
            .collect();
        if !matched_tracks.is_empty()
            && ios_cta_button(
                ui,
                ui.available_width(),
                &format!("Play {} Matched Tracks", matched_tracks.len()),
                Some(IconKind::Play),
                true,
                pal,
            )
            .clicked()
        {
            ctrl.play_tracks(matched_tracks, 0);
            ctrl.active_sheet = ActiveSheet::None;
        }
        ui.add_space(8.0);
        for m in &ctrl.spotify_matches {
            let status_txt = match m.status {
                TransferMatchStatus::Matched => "Matched",
                TransferMatchStatus::NeedsReview => "Review",
                TransferMatchStatus::NotFound => "Missing",
                TransferMatchStatus::Skipped => "Skipped",
            };
            ui.label(format!("[{status_txt}] {} ({:.0}%)", m.source.title, m.score * 100.0));
        }
    }
}

fn render_login_sheet(
    ui: &mut Ui,
    ctrl: &mut AppController,
    ctx: &egui::Context,
    now: f64,
    pal: &ResolvedPalette,
) {
    if ctrl.bridge.is_android() {
        if ios_cta_button(ui, ui.available_width(), "Sign in with Google WebView", Some(IconKind::Person), true, pal)
            .clicked()
        {
            ctrl.bridge.open_login_webview(LoginKind::YouTubeMusic, Some("https://music.youtube.com/"));
        }
        ui.add_space(12.0);
    }
    ios_group_card(ui, pal, |ui| {
        ui.label(RichText::new("Paste music.youtube.com Cookie Header").size(13.5).color(pal.text_dim));
        ui.add_space(6.0);
        ios_text_field(ui, ctrl, ctx, ActiveTextField::CookieHeader, "SAPISID=...; __Secure-3PAPISID=...", false, true, pal);
        ui.add_space(10.0);
        if ios_cta_button(ui, ui.available_width(), "Save Cookies", None, false, pal).clicked() {
            let raw = ctrl.cookie_input.clone();
            ctrl.apply_cookie_login(raw, now);
        }
    });
}

fn render_account_sheet(
    ui: &mut Ui,
    ctrl: &mut AppController,
    ctx: &egui::Context,
    now: f64,
    pal: &ResolvedPalette,
) {
    if ctrl.account.signed_in {
        ios_group_card(ui, pal, |ui| {
            ui.label(
                RichText::new(ctrl.account.account_name.as_deref().unwrap_or("Signed in"))
                    .size(18.0)
                    .strong()
                    .color(pal.text),
            );
            ui.add_space(12.0);
            if ios_cta_button(ui, ui.available_width(), "Sign Out", None, false, pal).clicked() {
                let _ = ctrl.bridge.delete_secret("ytm_cookie");
                ctrl.account = Default::default();
                ctrl.active_sheet = ActiveSheet::None;
                ctrl.push_toast("Signed out", false, now);
            }
        });
    } else {
        render_login_sheet(ui, ctrl, ctx, now, pal);
    }
}

fn render_speakers_sheet(ui: &mut Ui, ctrl: &mut AppController, pal: &ResolvedPalette) {
    if ios_cta_button(ui, ui.available_width(), "Scan Chromecast & AirPlay", Some(IconKind::Cast), true, pal).clicked() {
        ctrl.discover_cast_speakers();
    }
    ui.add_space(12.0);
    if ctrl.speakers.is_empty() {
        ios_group_card(ui, pal, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(RichText::new("No Chromecast or AirPlay speakers found yet.").size(14.5).color(pal.text_dim));
        });
    } else {
        ios_group_card(ui, pal, |ui| {
            for (i, sp) in ctrl.speakers.iter().enumerate() {
                ui.label(RichText::new(&sp.name).size(16.0).strong().color(pal.text));
                ui.label(RichText::new(format!("{:?} · {}:{}", sp.protocol, sp.host, sp.port)).size(13.0).color(pal.text_dim));
                if i + 1 < ctrl.speakers.len() {
                    ios_separator(ui, 0.0, pal);
                }
            }
        });
    }
}

fn render_command_palette(
    ui: &mut Ui,
    ctrl: &mut AppController,
    ctx: &egui::Context,
    pal: &ResolvedPalette,
) {
    ios_text_field(ui, ctrl, ctx, ActiveTextField::CommandPalette, "Jump to page or action...", false, false, pal);
    ui.add_space(10.0);
    let q = ctrl.command_query.to_lowercase();
    let actions: [(&str, IconKind, ActiveSheet, Option<Route>); 9] = [
        ("Go to Home", IconKind::Home, ActiveSheet::None, Some(Route::Home)),
        ("Go to Explore", IconKind::Explore, ActiveSheet::None, Some(Route::Explore)),
        ("Go to Search", IconKind::Search, ActiveSheet::None, Some(Route::Search)),
        ("Go to Library", IconKind::Library, ActiveSheet::None, Some(Route::Library)),
        ("Go to Settings", IconKind::Settings, ActiveSheet::None, Some(Route::Settings)),
        ("Equalizer", IconKind::Eq, ActiveSheet::Equalizer, None),
        ("Speed & Reverb", IconKind::Speed, ActiveSheet::SpeedEffects, None),
        ("Recognize Song", IconKind::Mic, ActiveSheet::Recognize, None),
        ("Spotify Transfer", IconKind::Transfer, ActiveSheet::Transfer, None),
    ];
    ios_group_card(ui, pal, |ui| {
        for (idx, (name, icon, sheet, route)) in actions.iter().enumerate() {
            if q.is_empty() || name.to_lowercase().contains(&q) {
                if ios_nav_row(ui, *icon, pal.accent, name, None, pal).clicked() {
                    if let Some(r) = route.clone() {
                        ctrl.navigate(r);
                        ctrl.active_sheet = ActiveSheet::None;
                    } else {
                        ctrl.active_sheet = *sheet;
                    }
                }
                if idx + 1 < actions.len() {
                    ios_separator(ui, 44.0, pal);
                }
            }
        }
    });
}

fn section_caption(ui: &mut Ui, title: &str, pal: &ResolvedPalette) {
    ui.add_space(6.0);
    ui.label(RichText::new(title.to_uppercase()).size(12.0).strong().color(pal.text_tertiary));
    ui.add_space(6.0);
}

pub fn render_settings_page(
    ui: &mut Ui,
    ctrl: &mut AppController,
    ctx: &egui::Context,
    mobile: bool,
    pal: &ResolvedPalette,
) {
    if !mobile {
        ui.label(RichText::new(ctrl.i18n.t("settings-title")).size(28.0).strong().color(pal.text));
        ui.add_space(8.0);
    }
    ios_text_field(ui, ctrl, ctx, ActiveTextField::SettingsFilter, "Filter settings...", true, false, pal);
    ui.add_space(12.0);

    let filter = ctrl.settings_filter.trim().to_lowercase();
    let show = |label: &str| filter.is_empty() || label.to_lowercase().contains(&filter);

    if show("appearance theme colors font icon") {
        section_caption(ui, "Appearance & Themes", pal);
        ios_group_card(ui, pal, |ui| {
            let mode_idx = match ctrl.settings.mode {
                AppearanceMode::System => 0,
                AppearanceMode::Dark => 1,
                AppearanceMode::Light => 2,
            };
            if let Some(next) = ios_segmented(ui, mode_idx, &["System", "Dark", "Light"], pal) {
                ctrl.settings.mode = match next {
                    0 => AppearanceMode::System,
                    1 => AppearanceMode::Dark,
                    _ => AppearanceMode::Light,
                };
                ctrl.mark_settings_dirty();
            }
            ui.add_space(10.0);

            ui.label(RichText::new("Built-in Themes (30)").size(14.5).color(pal.text_dim));
            ui.add_space(6.0);
            ScrollArea::horizontal().id_salt("settings_themes_scroll").show(ui, |ui| {
                ui.horizontal(|ui| {
                    for theme in builtin_themes() {
                        let active = ctrl.settings.theme_id == theme.id;
                        let bg_col = theme
                            .app
                            .page_bg
                            .as_deref()
                            .and_then(ytm_core::theme::parse_hex_color)
                            .map(|[r, g, b]| Color32::from_rgb(r, g, b))
                            .unwrap_or(Color32::from_rgb(20, 20, 26));
                        let acc_col = theme
                            .accent
                            .as_deref()
                            .and_then(ytm_core::theme::parse_hex_color)
                            .map(|[r, g, b]| Color32::from_rgb(r, g, b))
                            .unwrap_or(Color32::from_rgb(250, 45, 72));
                        let (tr, tresp) = ui.allocate_exact_size(Vec2::new(98.0, 62.0), Sense::click());
                        if ui.is_rect_visible(tr) {
                            let cr = CornerRadius::same(12);
                            ui.painter().rect_filled(tr, cr, pal.fill_tertiary);
                            if active {
                                ui.painter().rect_stroke(tr, cr, Stroke::new(2.0, pal.accent), egui::StrokeKind::Inside);
                            }
                            let c1 = Pos2::new(tr.center().x - 9.0, tr.top() + 20.0);
                            let c2 = Pos2::new(tr.center().x + 9.0, tr.top() + 20.0);
                            ui.painter().circle_filled(c1, 10.0, bg_col);
                            ui.painter().circle_stroke(c1, 10.0, Stroke::new(1.0, pal.separator));
                            ui.painter().circle_filled(c2, 10.0, acc_col);
                            let gal = ui.painter().layout_no_wrap(
                                theme.name.clone(),
                                egui::FontId::proportional(11.5),
                                if active { pal.accent } else { pal.text },
                            );
                            ui.painter().galley(
                                Pos2::new(tr.center().x - gal.size().x.min(90.0) * 0.5, tr.bottom() - 20.0),
                                gal,
                                pal.text,
                            );
                        }
                        if tresp.clicked() {
                            ctrl.bridge.haptic_feedback();
                            ctrl.settings.theme_id = theme.id.clone();
                            ctrl.settings.apply_theme_defaults();
                            ctrl.mark_settings_dirty();
                        }
                        ui.add_space(4.0);
                    }
                });
            });

            ios_separator(ui, 0.0, pal);
            ui.label(RichText::new("Font Family").size(14.5).color(pal.text_dim));
            ScrollArea::horizontal().id_salt("settings_fonts").show(ui, |ui| {
                ui.horizontal(|ui| {
                    for (id, label) in FONT_NAMES {
                        let sel = ctrl.settings.font_name.as_deref() == Some(*id);
                        if ios_filter_chip(ui, label, sel, pal).clicked() {
                            ctrl.settings.font_name = Some((*id).to_string());
                            ctrl.applied_font_name = None;
                            ctrl.mark_settings_dirty();
                        }
                    }
                });
            });

            ios_separator(ui, 0.0, pal);
            ui.label(RichText::new(format!("{}: {:.1}x", ctrl.i18n.t("settings-background-speed"), ctrl.settings.bg_speed)).size(14.5));
            ios_slider(ui, &mut ctrl.settings.bg_speed, 0.0..=3.0, ui.available_width(), pal);
            ui.label(RichText::new(format!("UI Scale: {:.2}x", ctrl.settings.ui_zoom)).size(14.5));
            ios_slider(ui, &mut ctrl.settings.ui_zoom, 0.85..=1.5, ui.available_width(), pal);

            ios_separator(ui, 0.0, pal);
            ui.label(RichText::new(ctrl.i18n.t("settings-app-icon")).size(14.5).color(pal.text_dim));
            ui.add_space(6.0);
            ScrollArea::horizontal().id_salt("settings_appicons").show(ui, |ui| {
                ui.horizontal(|ui| {
                    for (id, png) in [
                        ("classic", ICON_CLASSIC_PNG),
                        ("official", ICON_OFFICIAL_PNG),
                        ("smilering", ICON_SMILERING_PNG),
                        ("gear", ICON_GEAR_PNG),
                        ("wave", ICON_WAVE_PNG),
                        ("vinyl", ICON_VINYL_PNG),
                        ("lyrics", ICON_LYRICS_PNG),
                        ("duet", ICON_DUET_PNG),
                        ("kawarp", ICON_KAWARP_PNG),
                        ("fluent", ICON_FLUENT_PNG),
                    ] {
                        let tex = ctrl.style_icon_textures.entry(id.to_string()).or_insert_with(|| {
                            let im = image::load_from_memory(png).unwrap().to_rgba8();
                            let (w, h) = im.dimensions();
                            ctx.load_texture(
                                format!("appicon_{id}"),
                                ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &im),
                                TextureOptions::LINEAR,
                            )
                        }).clone();
                        let selected = ctrl.settings.app_icon == id;
                        let (ir, iresp) = ui.allocate_exact_size(Vec2::new(66.0, 76.0), Sense::click());
                        if ui.is_rect_visible(ir) {
                            let img_r = Rect::from_min_size(Pos2::new(ir.left() + 6.0, ir.top() + 2.0), Vec2::splat(54.0));
                            Image::new(&tex).corner_radius(CornerRadius::same(13)).fit_to_exact_size(img_r.size()).paint_at(ui, img_r);
                            if selected {
                                ui.painter().rect_stroke(img_r, CornerRadius::same(13), Stroke::new(2.2, pal.accent), egui::StrokeKind::Outside);
                            }
                            let lf = egui::FontId::proportional(11.5);
                            let lg = ui.painter().layout_no_wrap(id.to_string(), lf, if selected { pal.accent } else { pal.text_dim });
                            ui.painter().galley(Pos2::new(ir.center().x - lg.size().x * 0.5, img_r.bottom() + 4.0), lg, pal.text_dim);
                        }
                        if iresp.clicked() {
                            ctrl.bridge.haptic_feedback();
                            ctrl.settings.app_icon = id.to_string();
                            ctrl.bridge.set_app_icon_style(id);
                            ctrl.mark_settings_dirty();
                        }
                        ui.add_space(4.0);
                    }
                });
            });
        });
        ui.add_space(12.0);
    }

    if show("language locale translate") {
        section_caption(ui, "Language (22 Locales)", pal);
        ios_group_card(ui, pal, |ui| {
            ui.horizontal_wrapped(|ui| {
                for loc in LOCALES {
                    let active = ctrl.i18n.code == loc.code;
                    if ios_filter_chip(ui, loc.native_name, active, pal).clicked() {
                        ctrl.settings.language = Some(loc.code.to_string());
                        ctrl.i18n = ytm_core::i18n::I18n::new(Some(loc.code));
                        ctrl.mark_settings_dirty();
                    }
                }
            });
        });
        ui.add_space(12.0);
    }

    if show("playback audio eq normalization crossfeed silence") {
        section_caption(ui, "Playback & Audio", pal);
        ios_group_card(ui, pal, |ui| {
            let mut dsp = false;
            dsp |= ios_toggle_row(ui, "High quality audio", &mut ctrl.settings.high_quality_audio, pal);
            ios_separator(ui, 0.0, pal);
            dsp |= ios_toggle_row(ui, &ctrl.i18n.t("settings-skip-silence"), &mut ctrl.settings.skip_silence, pal);
            ios_separator(ui, 0.0, pal);
            dsp |= ios_toggle_row(ui, "SponsorBlock (skip non-music segments)", &mut ctrl.settings.skip_non_music_parts, pal);
            ios_separator(ui, 0.0, pal);
            dsp |= ios_toggle_row(ui, "Autoplay related songs", &mut ctrl.settings.autoplay, pal);
            ios_separator(ui, 0.0, pal);
            dsp |= ios_toggle_row(ui, "Smart Shuffle", &mut ctrl.settings.smart_shuffle, pal);
            ios_separator(ui, 0.0, pal);
            dsp |= ios_toggle_row(ui, "Keep screen awake while playing", &mut ctrl.settings.keep_screen_on, pal);
            ios_separator(ui, 0.0, pal);
            dsp |= ios_toggle_row(ui, "Mono audio", &mut ctrl.settings.mono_audio, pal);
            ios_separator(ui, 0.0, pal);

            ui.label(RichText::new(format!("Stereo balance: {:.2}", ctrl.settings.balance)).size(14.5));
            dsp |= ios_slider(ui, &mut ctrl.settings.balance, -1.0..=1.0, ui.available_width(), pal).changed();
            ios_separator(ui, 0.0, pal);

            ui.label(RichText::new("Loudness Normalization").size(14.5).color(pal.text_dim));
            let norm_idx = match ctrl.settings.normalization {
                NormalizationMode::Off => 0,
                NormalizationMode::Normal => 1,
                NormalizationMode::Quiet => 2,
            };
            if let Some(next) = ios_segmented(ui, norm_idx, &["Off", "Normal (-14)", "Quiet (-20)"], pal) {
                ctrl.settings.normalization = match next {
                    0 => NormalizationMode::Off,
                    1 => NormalizationMode::Normal,
                    _ => NormalizationMode::Quiet,
                };
                dsp = true;
            }
            ios_separator(ui, 0.0, pal);

            ui.label(RichText::new(ctrl.i18n.t("settings-headphone-crossfeed")).size(14.5).color(pal.text_dim));
            let cf_idx = match ctrl.settings.headphone_crossfeed {
                CrossfeedStrength::Off => 0,
                CrossfeedStrength::Light => 1,
                CrossfeedStrength::Medium => 2,
                CrossfeedStrength::Strong => 3,
            };
            if let Some(next) = ios_segmented(ui, cf_idx, &["Off", "Light", "Medium", "Strong"], pal) {
                ctrl.settings.headphone_crossfeed = match next {
                    0 => CrossfeedStrength::Off,
                    1 => CrossfeedStrength::Light,
                    2 => CrossfeedStrength::Medium,
                    _ => CrossfeedStrength::Strong,
                };
                dsp = true;
            }
            ios_separator(ui, 0.0, pal);

            ui.label(RichText::new("Crossfade Style").size(14.5).color(pal.text_dim));
            let cs_idx = match ctrl.settings.crossfade_style {
                CrossfadeStyle::Linear => 0,
                CrossfadeStyle::Smooth => 1,
                CrossfadeStyle::BassSwap => 2,
            };
            if let Some(next) = ios_segmented(ui, cs_idx, &["Linear", "Smooth", "Bass Swap"], pal) {
                ctrl.settings.crossfade_style = match next {
                    0 => CrossfadeStyle::Linear,
                    1 => CrossfadeStyle::Smooth,
                    _ => CrossfadeStyle::BassSwap,
                };
                ctrl.mark_settings_dirty();
            }
            ios_separator(ui, 0.0, pal);

            if ios_nav_row(ui, IconKind::Eq, pal.accent, "Open Equalizer & Speed Effects", None, pal).clicked() {
                ctrl.active_sheet = ActiveSheet::Equalizer;
            }

            if dsp {
                ctrl.sync_audio_dsp(None);
                ctrl.bridge.set_keep_screen_on(ctrl.settings.keep_screen_on);
                ctrl.mark_settings_dirty();
            }
        });
        ui.add_space(12.0);
    }

    if show("scrobble last.fm listenbrainz account integrations") {
        section_caption(ui, "Accounts & Scrobbling", pal);
        ios_group_card(ui, pal, |ui| {
            let acc_val = ctrl.account.account_name.clone();
            if ios_nav_row(
                ui,
                IconKind::Person,
                Color32::from_rgb(255, 149, 0),
                "YouTube Music Sign-In / Cookies",
                acc_val.as_deref(),
                pal,
            )
            .clicked()
            {
                ctrl.active_sheet = ActiveSheet::LoginCookie;
            }
            ios_separator(ui, 0.0, pal);

            ui.label(RichText::new("ListenBrainz Token").size(13.5).color(pal.text_dim));
            ui.add_space(4.0);
            let lb_sub = ios_text_field(
                ui,
                ctrl,
                ctx,
                ActiveTextField::ListenBrainzToken,
                "Paste user token",
                false,
                false,
                pal,
            );
            ui.add_space(6.0);
            if ios_cta_button(ui, ui.available_width(), "Connect ListenBrainz", None, false, pal).clicked() || lb_sub {
                ctrl.connect_listenbrainz();
            }
            if let Some(ref u) = ctrl.settings.listenbrainz_username {
                ui.label(RichText::new(format!("Connected as {u}")).size(13.0).color(pal.switch_on));
            }
            ios_separator(ui, 0.0, pal);

            ui.label(RichText::new("Last.fm API Key").size(13.5).color(pal.text_dim));
            ui.add_space(4.0);
            ios_text_field(ui, ctrl, ctx, ActiveTextField::LastFmKey, "API key", false, false, pal);
            ui.add_space(6.0);
            ui.label(RichText::new("Last.fm API Secret").size(13.5).color(pal.text_dim));
            ui.add_space(4.0);
            ios_text_field(ui, ctrl, ctx, ActiveTextField::LastFmSecret, "API secret", false, false, pal);
            ui.add_space(8.0);
            if ios_cta_button(ui, ui.available_width(), "Authenticate Last.fm", None, false, pal).clicked() {
                ctrl.start_lastfm_auth();
            }
            if let Some(ref u) = ctrl.settings.lastfm_username {
                ui.label(RichText::new(format!("Connected as {u}")).size(13.0).color(pal.switch_on));
            }
        });
        ui.add_space(12.0);
    }

    if show("downloads offline remote export import") {
        section_caption(ui, "Downloads & Remote", pal);
        ios_group_card(ui, pal, |ui| {
            ui.label(RichText::new("Preferred Download Format").size(14.5).color(pal.text_dim));
            let fmt_idx = if ctrl.settings.download_format == DownloadFormat::Aac { 0 } else { 1 };
            if let Some(next) = ios_segmented(ui, fmt_idx, &["AAC (M4A)", "Opus"], pal) {
                ctrl.settings.download_format = if next == 0 {
                    DownloadFormat::Aac
                } else {
                    DownloadFormat::Opus
                };
                ctrl.mark_settings_dirty();
            }
            ios_separator(ui, 0.0, pal);

            let mut timed_lrc = ctrl.settings.download_lyrics == FileLyricsMode::Timed;
            if ios_toggle_row(ui, "Save Timed LRC Lyrics", &mut timed_lrc, pal) {
                ctrl.settings.download_lyrics = if timed_lrc {
                    FileLyricsMode::Timed
                } else {
                    FileLyricsMode::Off
                };
                ctrl.mark_settings_dirty();
            }
            ios_separator(ui, 0.0, pal);

            if ios_toggle_row(ui, "Enable LAN Remote Server (127.0.0.1:28473)", &mut ctrl.settings.remote_enabled, pal) {
                if ctrl.settings.remote_enabled {
                    ctrl.maybe_start_remote();
                }
                ctrl.mark_settings_dirty();
            }
            ios_separator(ui, 0.0, pal);
            ui.add_space(4.0);
            if ios_cta_button(ui, ui.available_width(), "Reset All Settings to Defaults", None, false, pal).clicked() {
                ctrl.settings = Settings::default();
                ctrl.mark_settings_dirty();
            }
        });
    }
}
