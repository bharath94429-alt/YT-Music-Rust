use crate::icons::{IconKind, paint_icon};
use crate::state::{ActiveSheet, AppController, NowPlayingTab};
use crate::ui::pages::handle_track_action;
use crate::ui::theme_apply::ResolvedPalette;
use crate::ui::widgets::{
    artwork_box, format_duration_ms, ios_circle_button, ios_filter_chip, ios_group_card,
    ios_segmented, ios_separator, seek_slider, track_row, vector_icon_button,
};
use egui::{Align, Color32, CornerRadius, Layout, Pos2, Rect, RichText, ScrollArea, Sense, Ui, Vec2};
use ytm_core::lyrics::adjusted_playback_ms;
use ytm_core::model::{LikeStatus, RepeatMode, Track};

pub fn render_now_playing(
    ui: &mut Ui,
    ctrl: &mut AppController,
    ctx: &egui::Context,
    mobile: bool,
    now: f64,
    pal: &ResolvedPalette,
) {
    let Some(track) = ctrl.queue.current().cloned() else {
        ui.centered_and_justified(|ui| {
            ui.label(RichText::new("Nothing playing").size(18.0).color(pal.text_dim));
        });
        return;
    };

    if mobile {
        render_mobile_now_playing(ui, ctrl, ctx, &track, now, pal);
    } else {
        render_desktop_now_playing(ui, ctrl, ctx, &track, now, pal);
    }
}

fn render_mobile_now_playing(
    ui: &mut Ui,
    ctrl: &mut AppController,
    ctx: &egui::Context,
    track: &Track,
    now: f64,
    pal: &ResolvedPalette,
) {
    let full = ui.available_rect_before_wrap();
    let playing = ctrl.audio.state.playing.load(std::sync::atomic::Ordering::Relaxed);

    // 1. iOS Modal Grabber Pill (drag down to dismiss Now Playing)
    let (grab_r, grab_resp) = ui.allocate_exact_size(Vec2::new(full.width(), 22.0), Sense::click_and_drag());
    if ui.is_rect_visible(grab_r) {
        let pill = Rect::from_center_size(grab_r.center(), Vec2::new(40.0, 5.0));
        ui.painter().rect_filled(pill, CornerRadius::same(3), pal.text_tertiary.gamma_multiply(0.75));
    }
    if grab_resp.drag_stopped() && grab_resp.drag_delta().y > 24.0 {
        ctrl.bridge.haptic_feedback();
        ctrl.now_playing_open = false;
        ctrl.np_show_tab = false;
        return;
    }

    // 2. Top Header: Collapse chevron + centered Song/Video segmented toggle + More/DSP menu
    let (hdr_r, _) = ui.allocate_exact_size(Vec2::new(full.width(), 44.0), Sense::hover());
    ui.scope_builder(
        egui::UiBuilder::new().max_rect(Rect::from_min_size(hdr_r.min, Vec2::splat(44.0))),
        |ui| {
            if ios_circle_button(ui, 44.0, IconKind::ChevronDown, pal.text, pal.fill_tertiary, "Minimize")
                .clicked()
            {
                ctrl.bridge.haptic_feedback();
                ctrl.now_playing_open = false;
                ctrl.np_show_tab = false;
            }
        },
    );
    let seg_r = Rect::from_center_size(Pos2::new(hdr_r.center().x, hdr_r.center().y), Vec2::new(152.0, 34.0));
    ui.scope_builder(egui::UiBuilder::new().max_rect(seg_r), |ui| {
        let sel = if ctrl.video_mode { 1 } else { 0 };
        if let Some(next) = ios_segmented(ui, sel, &["Song", "Video"], pal) {
            ctrl.video_mode = next == 1;
        }
    });
    ui.scope_builder(
        egui::UiBuilder::new().max_rect(Rect::from_min_size(
            Pos2::new(hdr_r.right() - 44.0, hdr_r.top()),
            Vec2::splat(44.0),
        )),
        |ui| {
            if ios_circle_button(ui, 44.0, IconKind::More, pal.text, pal.fill_tertiary, "Track & Audio Options")
                .clicked()
            {
                let items = ctrl.queue.items.clone();
                let idx = ctrl.queue.current_index.unwrap_or(0);
                ctrl.open_track_actions(track.clone(), items, idx);
            }
        },
    );

    ui.add_space(6.0);

    // Reserve 54pt at the bottom for the pinned 4-button Apple Music Dock
    let dock_h = 54.0;
    let stage_rect = Rect::from_min_max(
        Pos2::new(full.left() + 14.0, ui.cursor().top()),
        Pos2::new(full.right() - 14.0, (full.bottom() - dock_h - 6.0).max(ui.cursor().top() + 180.0)),
    );

    if !ctrl.np_show_tab {
        // HERO ARTWORK + SCRUBBER + TRANSPORT STAGE
        ui.scope_builder(egui::UiBuilder::new().max_rect(stage_rect), |ui| {
            let controls_reserve = 236.0;
            let max_art_h = (stage_rect.height() - controls_reserve).clamp(160.0, 340.0);
            let max_art_w = (stage_rect.width() - 20.0).clamp(160.0, 340.0);
            let base_side = max_art_h.min(max_art_w);
            let scaled_side = base_side * ctrl.np_art_scale.clamp(0.84, 1.0);
            let art_pad = ((base_side - scaled_side) * 0.5).max(0.0);

            ui.add_space(art_pad);
            ui.vertical_centered(|ui| {
                let (art_slot, art_resp) = ui.allocate_exact_size(Vec2::splat(scaled_side), Sense::click());
                // Multi-layer soft ambient drop shadow under album artwork
                let cr = CornerRadius::same(16);
                ui.painter().rect_filled(
                    art_slot.translate(Vec2::new(0.0, 12.0)),
                    cr,
                    Color32::from_black_alpha(if pal.dark { 115 } else { 42 }),
                );
                if let Some(ref url) = track.thumbnail_url
                    && let Some(tex) = ctrl.request_image(ctx, url)
                {
                    egui::Image::new(&tex)
                        .corner_radius(cr)
                        .fit_to_exact_size(art_slot.size())
                        .paint_at(ui, art_slot);
                } else {
                    ui.painter().rect_filled(art_slot, cr, pal.surface_grouped);
                    paint_icon(
                        ui.painter(),
                        Rect::from_center_size(art_slot.center(), Vec2::splat(64.0)),
                        IconKind::Song,
                        pal.text_tertiary,
                    );
                }
                if art_resp.clicked() {
                    ctrl.now_playing_tab = NowPlayingTab::Lyrics;
                    ctrl.np_show_tab = true;
                }
            });
            ui.add_space(art_pad + 12.0);
            render_controls_column(ui, ctrl, track, true, now, pal);
        });
    } else {
        // FULL-VIEWPORT LYRICS / UP NEXT / RELATED / COMMENTS SUBVIEW
        ui.scope_builder(egui::UiBuilder::new().max_rect(stage_rect), |ui| {
            // Compact Now Playing mini strip while browsing Lyrics or Queue
            ui.horizontal(|ui| {
                artwork_box(ui, ctrl, ctx, track.thumbnail_url.as_deref(), Vec2::splat(46.0), 8.0, pal);
                ui.add_space(6.0);
                let title_w = (ui.available_width() - 98.0).max(80.0);
                ui.allocate_ui_with_layout(Vec2::new(title_w, 46.0), Layout::top_down(Align::Min), |ui| {
                    ui.with_layout(Layout::top_down(Align::Min), |ui| {
                        let t_clean = crate::fonts::sanitize_display_text(&track.title);
                        ui.add(egui::Label::new(RichText::new(t_clean).size(15.5).strong().color(pal.text)).truncate());
                        let a_clean = crate::fonts::sanitize_display_text(&track.artist_display());
                        ui.add(egui::Label::new(RichText::new(a_clean).size(13.0).color(pal.text_dim)).truncate());
                    });
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ios_circle_button(
                        ui,
                        44.0,
                        IconKind::ChevronDown,
                        pal.text,
                        pal.fill_tertiary,
                        "Show Artwork",
                    )
                    .clicked()
                    {
                        ctrl.np_show_tab = false;
                    }
                    if vector_icon_button(
                        ui,
                        44.0,
                        if playing { IconKind::Pause } else { IconKind::Play },
                        pal.text,
                        Some(pal.fill_tertiary),
                        "Play/Pause",
                    )
                    .clicked()
                    {
                        ctrl.toggle_play_pause();
                    }
                });
            });
            ui.add_space(8.0);
            render_tabs_bar(ui, ctrl, pal);
            ui.add_space(8.0);
            ScrollArea::vertical()
                .id_salt(("np_mobile_tab", ctrl.now_playing_tab))
                .show(ui, |ui| {
                    render_active_tab(ui, ctrl, ctx, &track.video_id, true, pal);
                });
        });
    }

    // 3. Pinned Bottom 4-Icon Apple Music Dock (Lyrics, Cast/Speakers, Up Next, EQ)
    let dock_r = Rect::from_min_max(
        Pos2::new(full.left() + 16.0, full.bottom() - dock_h),
        Pos2::new(full.right() - 16.0, full.bottom()),
    );
    ui.scope_builder(egui::UiBuilder::new().max_rect(dock_r), |ui| {
        ui.columns(4, |cols| {
            let lyrics_active = ctrl.np_show_tab && ctrl.now_playing_tab == NowPlayingTab::Lyrics;
            cols[0].vertical_centered(|ui| {
                let col = if lyrics_active { pal.accent } else { pal.text_dim };
                let bg = if lyrics_active { Some(pal.accent.gamma_multiply(0.18)) } else { Some(pal.fill_tertiary) };
                if vector_icon_button(ui, 44.0, IconKind::Lyrics, col, bg, "Lyrics").clicked() {
                    ctrl.bridge.haptic_feedback();
                    if lyrics_active {
                        ctrl.np_show_tab = false;
                    } else {
                        ctrl.now_playing_tab = NowPlayingTab::Lyrics;
                        ctrl.np_show_tab = true;
                    }
                }
            });

            cols[1].vertical_centered(|ui| {
                if vector_icon_button(ui, 44.0, IconKind::Cast, pal.text_dim, Some(pal.fill_tertiary), "Speakers / Cast")
                    .clicked()
                {
                    ctrl.bridge.haptic_feedback();
                    ctrl.active_sheet = ActiveSheet::Speakers;
                    ctrl.discover_cast_speakers();
                }
            });

            let queue_active = ctrl.np_show_tab && ctrl.now_playing_tab != NowPlayingTab::Lyrics;
            cols[2].vertical_centered(|ui| {
                let col = if queue_active { pal.accent } else { pal.text_dim };
                let bg = if queue_active { Some(pal.accent.gamma_multiply(0.18)) } else { Some(pal.fill_tertiary) };
                if vector_icon_button(ui, 44.0, IconKind::Queue, col, bg, "Up Next").clicked() {
                    ctrl.bridge.haptic_feedback();
                    if queue_active {
                        ctrl.np_show_tab = false;
                    } else {
                        ctrl.now_playing_tab = NowPlayingTab::UpNext;
                        ctrl.np_show_tab = true;
                    }
                }
            });

            cols[3].vertical_centered(|ui| {
                let eq_col = if ctrl.settings.eq_enabled { pal.accent } else { pal.text_dim };
                if vector_icon_button(ui, 44.0, IconKind::Eq, eq_col, Some(pal.fill_tertiary), "Equalizer")
                    .clicked()
                {
                    ctrl.bridge.haptic_feedback();
                    ctrl.active_sheet = ActiveSheet::Equalizer;
                }
            });
        });
    });
}

fn render_desktop_now_playing(
    ui: &mut Ui,
    ctrl: &mut AppController,
    ctx: &egui::Context,
    track: &Track,
    now: f64,
    pal: &ResolvedPalette,
) {
    ui.horizontal(|ui| {
        if ios_circle_button(ui, 44.0, IconKind::ChevronDown, pal.text, pal.fill_tertiary, "Minimize")
            .clicked()
        {
            ctrl.now_playing_open = false;
        }
        ui.add_space(10.0);
        ui.allocate_ui_with_layout(Vec2::new(152.0, 44.0), Layout::top_down(Align::Min), |ui| {
            let sel = if ctrl.video_mode { 1 } else { 0 };
            if let Some(next) = ios_segmented(ui, sel, &["Song", "Video"], pal) {
                ctrl.video_mode = next == 1;
            }
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ios_circle_button(ui, 44.0, IconKind::More, pal.text, pal.fill_tertiary, "More options").clicked() {
                let items = ctrl.queue.items.clone();
                let idx = ctrl.queue.current_index.unwrap_or(0);
                ctrl.open_track_actions(track.clone(), items, idx);
            }
            if ios_circle_button(ui, 44.0, IconKind::Eq, pal.text, pal.fill_tertiary, "Equalizer").clicked() {
                ctrl.active_sheet = ActiveSheet::Equalizer;
            }
            if ios_circle_button(ui, 44.0, IconKind::Speed, pal.text, pal.fill_tertiary, "Speed & effects").clicked() {
                ctrl.active_sheet = ActiveSheet::SpeedEffects;
            }
            if ios_circle_button(ui, 44.0, IconKind::Jam, pal.text, pal.fill_tertiary, "Jam").clicked() {
                ctrl.active_sheet = ActiveSheet::Jam;
            }
        });
    });

    ui.add_space(10.0);
    let total_w = ui.available_width();
    let left_w = (total_w * 0.44).clamp(300.0, 520.0);
    ui.columns(2, |cols| {
        cols[0].vertical_centered(|ui| {
            let art_side = ((left_w - 40.0) * ctrl.np_art_scale.clamp(0.86, 1.0)).clamp(200.0, 380.0);
            artwork_box(
                ui,
                ctrl,
                ctx,
                track.thumbnail_url.as_deref(),
                Vec2::splat(art_side),
                18.0,
                pal,
            );
            ui.add_space(16.0);
            render_controls_column(ui, ctrl, track, false, now, pal);
        });
        cols[1].vertical(|ui| {
            render_tabs_bar(ui, ctrl, pal);
            ui.add_space(8.0);
            ScrollArea::vertical()
                .id_salt(("np_tab_scroll", ctrl.now_playing_tab))
                .show(ui, |ui| {
                    render_active_tab(ui, ctrl, ctx, &track.video_id, false, pal);
                });
        });
    });
}

fn render_controls_column(
    ui: &mut Ui,
    ctrl: &mut AppController,
    track: &Track,
    mobile: bool,
    now: f64,
    pal: &ResolvedPalette,
) {
    ui.horizontal(|ui| {
        let info_w = (ui.available_width() - 56.0).max(120.0);
        ui.allocate_ui_with_layout(Vec2::new(info_w, 52.0), Layout::top_down(Align::Min), |ui| {
            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                let t_clean = crate::fonts::sanitize_display_text(&track.title);
                ui.add(
                    egui::Label::new(
                        RichText::new(t_clean)
                            .size(if mobile { 21.0 } else { 22.0 })
                            .strong()
                            .color(pal.text),
                    )
                    .truncate(),
                );
                let a_clean = crate::fonts::sanitize_display_text(&track.artist_display());
                ui.add(
                    egui::Label::new(RichText::new(a_clean).size(16.0).color(pal.text_dim))
                        .truncate(),
                );
            });
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let liked = track.like_status == LikeStatus::Like;
            if ios_circle_button(
                ui,
                44.0,
                if liked { IconKind::LikeFilled } else { IconKind::Like },
                if liked { pal.accent } else { pal.text },
                pal.fill_tertiary,
                "Favorite",
            )
            .clicked()
            {
                ctrl.bridge.haptic_feedback();
                ctrl.toggle_like_current(LikeStatus::Like, now);
            }
        });
    });

    if ctrl.queue.ab_loop.a_ms.is_some() || ctrl.queue.ab_loop.b_ms.is_some() {
        ui.add_space(4.0);
        let a_str = ctrl.queue.ab_loop.a_ms.map(format_duration_ms).unwrap_or_else(|| "--".into());
        let b_str = ctrl.queue.ab_loop.b_ms.map(format_duration_ms).unwrap_or_else(|| "--".into());
        if ios_filter_chip(ui, &format!("A-B Loop {a_str}..{b_str}  ✕"), true, pal).clicked() {
            ctrl.queue.ab_loop.clear();
        }
    }

    ui.add_space(4.0);
    let pos_ms = ctrl.audio.state.position_ms.load(std::sync::atomic::Ordering::Relaxed);
    let dur_ms = ctrl
        .audio
        .state
        .duration_ms
        .load(std::sync::atomic::Ordering::Relaxed)
        .max(track.duration_ms.unwrap_or(0));
    let segs = ctrl
        .sponsor_by_vid
        .get(&track.video_id)
        .cloned()
        .unwrap_or_default();

    if let Some(target) = seek_slider(
        ui,
        pos_ms,
        dur_ms,
        &segs,
        ctrl.queue.ab_loop.a_ms,
        ctrl.queue.ab_loop.b_ms,
        pal,
    ) {
        ctrl.seek_to_ms(target);
    }

    ui.horizontal(|ui| {
        ui.label(RichText::new(format_duration_ms(pos_ms)).size(12.5).color(pal.text_tertiary));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let right_txt = if ctrl.settings.time_left && dur_ms >= pos_ms {
                format!("-{}", format_duration_ms(dur_ms - pos_ms))
            } else {
                format_duration_ms(dur_ms)
            };
            if ui
                .add(egui::Label::new(RichText::new(right_txt).size(12.5).color(pal.text_tertiary)).sense(Sense::click()))
                .clicked()
            {
                ctrl.settings.time_left = !ctrl.settings.time_left;
                ctrl.mark_settings_dirty();
            }
        });
    });

    ui.add_space(10.0);
    let playing = ctrl.audio.state.playing.load(std::sync::atomic::Ordering::Relaxed);
    ui.horizontal_centered(|ui| {
        if vector_icon_button(
            ui,
            44.0,
            IconKind::Shuffle,
            if ctrl.queue.smart_shuffle { pal.accent } else { pal.text_dim },
            Some(pal.fill_tertiary),
            "Smart shuffle",
        )
        .clicked()
        {
            ctrl.bridge.haptic_feedback();
            ctrl.queue.toggle_smart_shuffle();
        }
        ui.add_space(10.0);
        if vector_icon_button(ui, 52.0, IconKind::Prev, pal.text, Some(pal.fill_tertiary), "Previous").clicked() {
            ctrl.bridge.haptic_feedback();
            if let Some((_, restart)) = ctrl.queue.step_previous(pos_ms) {
                if restart {
                    ctrl.seek_to_ms(0);
                } else {
                    ctrl.start_current_track();
                }
            }
        }
        ui.add_space(14.0);
        let (p_rect, p_resp) = ui.allocate_exact_size(Vec2::splat(70.0), Sense::click());
        let p_col = if p_resp.is_pointer_button_down_on() {
            pal.accent.gamma_multiply(0.84)
        } else {
            pal.accent
        };
        ui.painter().circle_filled(p_rect.center(), 33.0, p_col);
        paint_icon(
            ui.painter(),
            Rect::from_center_size(p_rect.center(), Vec2::splat(28.0)),
            if playing { IconKind::Pause } else { IconKind::Play },
            pal.on_accent,
        );
        if p_resp.clicked() {
            ctrl.bridge.haptic_feedback();
            ctrl.toggle_play_pause();
        }
        ui.add_space(14.0);
        if vector_icon_button(ui, 52.0, IconKind::Next, pal.text, Some(pal.fill_tertiary), "Next").clicked() {
            ctrl.bridge.haptic_feedback();
            if ctrl.queue.advance_next(true).is_some() {
                ctrl.start_current_track();
            }
        }
        ui.add_space(10.0);
        let rep_icon = if ctrl.queue.repeat == RepeatMode::One {
            IconKind::RepeatOne
        } else {
            IconKind::Repeat
        };
        let rep_col = if ctrl.queue.repeat != RepeatMode::Off {
            pal.accent
        } else {
            pal.text_dim
        };
        if vector_icon_button(ui, 44.0, rep_icon, rep_col, Some(pal.fill_tertiary), "Repeat").clicked() {
            ctrl.bridge.haptic_feedback();
            ctrl.queue.repeat = match ctrl.queue.repeat {
                RepeatMode::Off => RepeatMode::All,
                RepeatMode::All => RepeatMode::One,
                RepeatMode::One => RepeatMode::Off,
            };
        }
    });
}

fn render_tabs_bar(ui: &mut Ui, ctrl: &mut AppController, pal: &ResolvedPalette) {
    let sel = match ctrl.now_playing_tab {
        NowPlayingTab::UpNext => 0,
        NowPlayingTab::Lyrics => 1,
        NowPlayingTab::Related => 2,
        NowPlayingTab::Comments => 3,
    };
    if let Some(next) = ios_segmented(ui, sel, &["Up Next", "Lyrics", "Related", "Comments"], pal) {
        ctrl.now_playing_tab = match next {
            0 => NowPlayingTab::UpNext,
            1 => NowPlayingTab::Lyrics,
            2 => NowPlayingTab::Related,
            _ => NowPlayingTab::Comments,
        };
    }
}

fn render_active_tab(
    ui: &mut Ui,
    ctrl: &mut AppController,
    ctx: &egui::Context,
    video_id: &str,
    mobile: bool,
    pal: &ResolvedPalette,
) {
    match ctrl.now_playing_tab {
        NowPlayingTab::UpNext => {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("{} tracks in queue", ctrl.queue.items.len()))
                        .size(13.5)
                        .color(pal.text_dim),
                );
                if !ctrl.queue.undo_stack.is_empty() && ios_filter_chip(ui, "Undo", false, pal).clicked() {
                    ctrl.queue.undo();
                }
            });
            ui.add_space(6.0);
            let items = ctrl.queue.items.clone();
            let cur_idx = ctrl.queue.current_index;
            ios_group_card(ui, pal, |ui| {
                let n = items.len();
                for (i, tr) in items.iter().enumerate() {
                    let is_cur = Some(i) == cur_idx;
                    let act = track_row(ui, ctrl, ctx, tr, i, is_cur, mobile, pal);
                    handle_track_action(ctrl, tr, items.clone(), i, act);
                    if i + 1 < n {
                        ios_separator(ui, if mobile { 66.0 } else { 96.0 }, pal);
                    }
                }
            });
        }
        NowPlayingTab::Lyrics => {
            render_lyrics_view(ui, ctrl, video_id, pal);
        }
        NowPlayingTab::Related => {
            let rel = ctrl.related_by_vid.get(video_id).cloned().unwrap_or_default();
            if rel.is_empty() {
                ios_group_card(ui, pal, |ui| {
                    ui.label(RichText::new("No related tracks loaded").size(15.0).color(pal.text_dim));
                });
            } else {
                let cur_id = ctrl.queue.current().map(|t| t.video_id.clone()).unwrap_or_default();
                ios_group_card(ui, pal, |ui| {
                    let n = rel.len();
                    for (i, tr) in rel.iter().enumerate() {
                        let act = track_row(ui, ctrl, ctx, tr, i, tr.video_id == cur_id, mobile, pal);
                        handle_track_action(ctrl, tr, rel.clone(), i, act);
                        if i + 1 < n {
                            ios_separator(ui, if mobile { 66.0 } else { 96.0 }, pal);
                        }
                    }
                });
            }
        }
        NowPlayingTab::Comments => {
            let cmts = ctrl.comments_by_vid.get(video_id).cloned().unwrap_or_default();
            if cmts.is_empty() {
                ios_group_card(ui, pal, |ui| {
                    ui.label(RichText::new("No comments available").size(15.0).color(pal.text_dim));
                });
            } else {
                for c in &cmts {
                    ios_group_card(ui, pal, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&c.author).strong().size(14.0).color(pal.text));
                            ui.label(RichText::new(&c.published_text).size(12.0).color(pal.text_tertiary));
                        });
                        ui.add_space(4.0);
                        ui.add(egui::Label::new(RichText::new(&c.text).size(14.5).color(pal.text)).wrap());
                        if !c.likes_text.is_empty() {
                            ui.add_space(4.0);
                            ui.label(RichText::new(format!("{} likes", c.likes_text)).size(12.0).color(pal.text_dim));
                        }
                    });
                    ui.add_space(8.0);
                }
            }
        }
    }
}

fn render_lyrics_view(ui: &mut Ui, ctrl: &mut AppController, video_id: &str, pal: &ResolvedPalette) {
    ui.horizontal_wrapped(|ui| {
        if ios_filter_chip(
            ui,
            if ctrl.settings.show_trans { "Hide Translation" } else { "Translate" },
            ctrl.settings.show_trans,
            pal,
        )
        .clicked()
        {
            ctrl.settings.show_trans = !ctrl.settings.show_trans;
            if ctrl.settings.show_trans {
                ctrl.trigger_translate_lyrics(video_id);
            }
            ctrl.mark_settings_dirty();
        }
        if ios_filter_chip(
            ui,
            if ctrl.settings.show_romans { "Hide Romanization" } else { "Romanize" },
            ctrl.settings.show_romans,
            pal,
        )
        .clicked()
        {
            ctrl.settings.show_romans = !ctrl.settings.show_romans;
            ctrl.mark_settings_dirty();
        }
        ui.add(egui::DragValue::new(&mut ctrl.settings.lyric_offset_ms).suffix(" ms").prefix("Offset "));
    });
    ui.add_space(8.0);

    let Some(lyr) = ctrl.lyrics_by_vid.get(video_id).cloned() else {
        ios_group_card(ui, pal, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(16.0);
                ui.label(RichText::new("No lyrics found for this track").size(16.0).color(pal.text_dim));
                ui.add_space(16.0);
            });
        });
        return;
    };
    ui.label(RichText::new(format!("Source: {}", lyr.source)).size(12.5).color(pal.text_tertiary));
    ui.add_space(10.0);

    let raw_ms = ctrl.audio.state.position_ms.load(std::sync::atomic::Ordering::Relaxed);
    let pos_ms = adjusted_playback_ms(
        raw_ms,
        lyr.sync_type,
        ctrl.settings.lyric_offset_ms,
        ctrl.settings.lyric_trim_word_ms,
        ctrl.settings.lyric_trim_line_ms,
        0,
    );
    let active_idx = lyr.lines.iter().rposition(|l| pos_ms >= l.start_ms);

    let mut seek_target = None;
    for (idx, line) in lyr.lines.iter().enumerate() {
        let is_active = Some(idx) == active_idx;
        let is_past = active_idx.map(|a| idx < a).unwrap_or(false);
        let col = if is_active {
            Color32::WHITE
        } else if is_past {
            pal.text_dim.gamma_multiply(0.65)
        } else {
            pal.text_dim
        };

        let scale = ctrl.settings.lyric_scale.clamp(0.7, 1.8);
        let px = (if is_active { 24.0 } else { 19.0 }) * scale;
        if line.words.is_empty() {
            let clean = crate::fonts::sanitize_display_text(&line.text);
            if ui
                .add(
                    egui::Label::new(RichText::new(clean).size(px).strong().color(col))
                        .wrap()
                        .sense(Sense::click()),
                )
                .clicked()
            {
                seek_target = Some(line.start_ms);
            }
        } else {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                for w in &line.words {
                    let word_lit = pos_ms >= w.start_ms;
                    let wcol = if is_active && word_lit { pal.accent } else { col };
                    let clean_w = crate::fonts::sanitize_display_text(&w.text);
                    if ui
                        .add(
                            egui::Label::new(RichText::new(clean_w).size(px).strong().color(wcol))
                                .sense(Sense::click()),
                        )
                        .clicked()
                    {
                        seek_target = Some(w.start_ms);
                    }
                }
            });
        }
        if ctrl.settings.show_romans
            && let Some(ref rom) = line.romanized
        {
            ui.label(
                RichText::new(crate::fonts::sanitize_display_text(rom))
                    .size(14.0 * ctrl.settings.translation_scale)
                    .color(pal.text_dim),
            );
        }
        if ctrl.settings.show_trans
            && let Some(ref tr) = line.translated
        {
            ui.label(
                RichText::new(crate::fonts::sanitize_display_text(tr))
                    .size(14.5 * ctrl.settings.translation_scale)
                    .color(pal.accent),
            );
        }
        ui.add_space(10.0);
    }

    if let Some(ms) = seek_target {
        ctrl.bridge.haptic_feedback();
        ctrl.seek_to_ms(ms);
    }
}
