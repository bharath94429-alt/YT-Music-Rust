use crate::fonts::install_fonts;
use crate::icons::{IconKind, paint_icon};
use crate::shader::{KawarpCallback, KawarpUniformPod};
use crate::state::{ActiveSheet, AppController, Route};
use crate::ui::dialogs::render_active_sheet;
use crate::ui::now_playing::render_now_playing;
use crate::ui::pages::{draw_logo_badge, render_page};
use crate::ui::theme_apply::{ResolvedPalette, apply_egui_visuals, resolve_palette};
use crate::ui::widgets::{artwork_box, ios_circle_button, ios_text_field, seek_slider, vector_icon_button};
use egui::{Align, Color32, CornerRadius, Layout, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2};
use ytm_core::model::LikeStatus;

pub fn draw_app_frame(ctrl: &mut AppController, root_ui: &mut egui::Ui) {
    let ctx = root_ui.ctx().clone();
    let now = ctx.input(|i| i.time);
    let dt = ctx.input(|i| i.stable_dt.min(0.05));

    if ctrl.bridge.poll_back_pressed() {
        ctrl.handle_back();
    }

    if ctrl.applied_font_name != ctrl.settings.font_name {
        install_fonts(&ctx, ctrl.settings.font_name.as_deref());
        ctrl.applied_font_name = ctrl.settings.font_name.clone();
    }

    ctrl.tick(&ctx, now, dt);

    let theme = ctrl.active_theme();
    let c1 = ctrl.backdrop.current.color1;
    let dyn_rgb = [(c1[0] * 255.0) as u8, (c1[1] * 255.0) as u8, (c1[2] * 255.0) as u8];
    let pal = resolve_palette(theme, &ctrl.settings, ctrl.theme_conf.as_ref(), Some(dyn_rgb));
    apply_egui_visuals(&ctx, &pal, ctrl.settings.ui_zoom);

    let screen = ctx.content_rect();
    let insets = ctrl.bridge.system_insets();
    let mobile = screen.width() < 700.0 || ctrl.bridge.is_android() && screen.width() < 860.0;

    // 1. Background (Kawarp GPU Shader OR Flat solid fallback)
    paint_backdrop(&ctx, ctrl, screen, &pal);

    // 2. Main Shell (Desktop Sidebar + Player OR iOS Mobile Tab Bar + Floating Mini-Player + Collapsing Nav Bar)
    let bottom_pad = insets.bottom.max(insets.ime_bottom);
    let left_inset = insets.left.max(0.0);
    let right_inset = insets.right.max(0.0);
    let top_inset = insets.top.max(0.0);

    if mobile && !ctrl.now_playing_open && ctrl.active_sheet == ActiveSheet::None && !ctrl.nav_history.is_empty() {
        handle_ios_edge_back(&ctx, ctrl, screen, left_inset);
    }

    egui::CentralPanel::default()
        .frame(egui::Frame::NONE)
        .show(root_ui, |ui| {
            let safe_main = Rect::from_min_max(
                Pos2::new(screen.left() + left_inset, screen.top() + top_inset),
                Pos2::new(screen.right() - right_inset, screen.bottom()),
            );
            let has_track = ctrl.queue.current().is_some();
            if ctrl.now_playing_open {
                let adj = Rect::from_min_max(
                    safe_main.min + Vec2::new(if mobile { 4.0 } else { 18.0 }, 2.0),
                    Pos2::new(
                        safe_main.right() - if mobile { 4.0 } else { 18.0 },
                        (safe_main.bottom() - bottom_pad).max(safe_main.top() + 140.0),
                    ),
                );
                ui.scope_builder(egui::UiBuilder::new().max_rect(adj), |ui| {
                    render_now_playing(ui, ctrl, &ctx, mobile, now, &pal);
                });
            } else if mobile {
                render_mobile_shell(ui, ctrl, &ctx, safe_main, has_track, bottom_pad, &pal);
            } else {
                let desktop_rect = Rect::from_min_max(
                    safe_main.min,
                    Pos2::new(safe_main.right(), (safe_main.bottom() - insets.bottom).max(safe_main.top() + 120.0)),
                );
                ui.scope_builder(egui::UiBuilder::new().max_rect(desktop_rect), |ui| {
                    render_desktop_shell(ui, ctrl, &ctx, has_track, now, &pal);
                });
            }
        });

    // 3. Modals & iOS Bottom Sheets
    render_active_sheet(ctrl, &ctx, mobile, insets.bottom.max(insets.ime_bottom), now, &pal);

    // 4. iOS Top Floating Banner / Desktop Bottom Toast
    render_toasts(&ctx, ctrl, screen, mobile, top_inset, bottom_pad, &pal);

    let playing = ctrl.audio.state.playing.load(std::sync::atomic::Ordering::Relaxed);
    if playing || (ctrl.settings.anim_bg && !ctrl.settings.flat_bg) || ctrl.recognizing {
        ctx.request_repaint();
    }
}

fn handle_ios_edge_back(ctx: &egui::Context, ctrl: &mut AppController, screen: Rect, left_inset: f32) {
    let edge_x = screen.left() + left_inset + 28.0;
    let triggered = ctx.input(|i| {
        if let (Some(press), Some(cur)) = (i.pointer.press_origin(), i.pointer.interact_pos()) {
            press.x <= edge_x
                && i.pointer.any_released()
                && cur.x - press.x > 64.0
                && (cur.y - press.y).abs() < 80.0
        } else {
            false
        }
    });
    if triggered {
        ctrl.bridge.haptic_feedback();
        ctrl.handle_back();
    }
}

fn paint_backdrop(
    ctx: &egui::Context,
    ctrl: &AppController,
    screen: Rect,
    pal: &ResolvedPalette,
) {
    let painter = ctx.layer_painter(egui::LayerId::background());
    painter.rect_filled(screen, CornerRadius::ZERO, pal.page_bg);

    if !ctrl.settings.flat_bg && ctrl.settings.anim_bg {
        let u = ctrl.backdrop.current;
        let dim = if ctrl.now_playing_open {
            ctrl.active_theme().background.np_dim.unwrap_or(0.32)
        } else {
            ctrl.active_theme().background.page_dim.unwrap_or(0.60)
        };
        let pod = KawarpUniformPod {
            blend: 1.0,
            time: u.time,
            intensity: u.intensity,
            scale: u.scale,
            saturation: u.saturation,
            dim,
            resolution: [screen.width(), screen.height()],
            contrast: ctrl.active_theme().background.np_contrast.unwrap_or(1.05),
            dither: u.dither,
            rotate: u.time * 0.12,
            alpha: if ctrl.now_playing_open { 0.90 } else { 0.56 },
        };
        let cb = egui_wgpu::Callback::new_paint_callback(
            screen,
            KawarpCallback {
                uniforms: pod,
                tex_swap: std::sync::Arc::clone(&ctrl.tex_swap),
            },
        );
        painter.add(cb);
    }
}

fn render_desktop_shell(
    ui: &mut Ui,
    ctrl: &mut AppController,
    ctx: &egui::Context,
    has_track: bool,
    now: f64,
    pal: &ResolvedPalette,
) {
    let player_h = if has_track { pal.bar_height.max(72.0) + 14.0 } else { 0.0 };
    let side_w = if ctrl.settings.sidebar_collapsed { 72.0 } else { 228.0 };
    let full = ui.available_rect_before_wrap();

    let side_rect = Rect::from_min_max(full.min, Pos2::new(full.left() + side_w, full.bottom() - player_h));
    let main_rect = Rect::from_min_max(
        Pos2::new(side_rect.right(), full.top()),
        Pos2::new(full.right(), full.bottom() - player_h),
    );

    // Sidebar (iPadOS / macOS Sidebar Glass)
    ui.painter().rect_filled(side_rect, CornerRadius::ZERO, pal.sidebar_bg);
    ui.painter().line_segment(
        [Pos2::new(side_rect.right(), side_rect.top()), Pos2::new(side_rect.right(), side_rect.bottom())],
        Stroke::new(0.7, pal.separator),
    );
    ui.scope_builder(egui::UiBuilder::new().max_rect(side_rect.shrink2(Vec2::new(10.0, 12.0))), |ui| {
        ui.horizontal(|ui| {
            draw_logo_badge(ui, pal);
            if !ctrl.settings.sidebar_collapsed {
                ui.label(RichText::new("ytm-rs").size(18.0).strong().color(pal.text));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.small_button(if ctrl.settings.sidebar_collapsed { "»" } else { "«" }).clicked() {
                    ctrl.settings.sidebar_collapsed = !ctrl.settings.sidebar_collapsed;
                    ctrl.mark_settings_dirty();
                }
            });
        });
        ui.add_space(12.0);
        for (route, icon, label) in [
            (Route::Home, IconKind::Home, ctrl.i18n.t("settings-home")),
            (Route::Explore, IconKind::Explore, ctrl.i18n.t("nav-explore")),
            (Route::Search, IconKind::Search, ctrl.i18n.t("settings-search")),
            (Route::Library, IconKind::Library, ctrl.i18n.t("nav-library")),
            (Route::Downloads, IconKind::Download, ctrl.i18n.t("settings-downloads")),
            (Route::Settings, IconKind::Settings, ctrl.i18n.t("settings-title")),
        ] {
            let active = ctrl.route == route;
            let fill = if active { pal.accent.gamma_multiply(0.20) } else { Color32::TRANSPARENT };
            let (row_r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 44.0), Sense::click());
            ui.painter().rect_filled(row_r, CornerRadius::same(10), fill);
            ui.scope_builder(egui::UiBuilder::new().max_rect(row_r.shrink2(Vec2::new(10.0, 6.0))), |ui| {
                ui.horizontal(|ui| {
                    let (ir, _) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
                    crate::icons::paint_icon(ui.painter(), ir, icon, if active { pal.accent } else { pal.text_dim });
                    if !ctrl.settings.sidebar_collapsed {
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new(label)
                                .size(15.0)
                                .strong()
                                .color(if active { pal.accent } else { pal.text }),
                        );
                    }
                });
            });
            if resp.clicked() {
                ctrl.navigate(route);
            }
        }

        ui.add_space(14.0);
        if !ctrl.settings.sidebar_collapsed {
            if ui.button("Recognize Song").clicked() {
                ctrl.start_recognition();
            }
            if ui.button("Jam Together").clicked() {
                ctrl.active_sheet = ActiveSheet::Jam;
            }
            if ui.button("Command Palette").clicked() {
                ctrl.active_sheet = ActiveSheet::CommandPalette;
            }
        }
    });

    // Main Content Area + Top Search Bar
    ui.scope_builder(egui::UiBuilder::new().max_rect(main_rect.shrink2(Vec2::new(20.0, 12.0))), |ui| {
        ui.horizontal(|ui| {
            if !ctrl.nav_history.is_empty()
                && ios_circle_button(ui, 44.0, IconKind::ChevronLeft, pal.accent, pal.fill_tertiary, "Back").clicked()
            {
                ctrl.handle_back();
            }
            ui.allocate_ui_with_layout(Vec2::new(320.0, 44.0), Layout::top_down(Align::Min), |ui| {
                if ios_text_field(
                    ui,
                    ctrl,
                    ctx,
                    crate::state::ActiveTextField::Search,
                    &ctrl.i18n.t("nav-search-music"),
                    true,
                    false,
                    pal,
                ) {
                    let q = ctrl.search_input.clone();
                    ctrl.run_search(q);
                }
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let acc_lbl = ctrl
                    .account
                    .account_name
                    .clone()
                    .unwrap_or_else(|| ctrl.i18n.t("nav-sign-in"));
                if ui.button(acc_lbl).clicked() {
                    ctrl.active_sheet = ActiveSheet::Account;
                }
                if ios_circle_button(ui, 44.0, IconKind::Cast, pal.text_dim, pal.fill_tertiary, "Speakers").clicked() {
                    ctrl.active_sheet = ActiveSheet::Speakers;
                    ctrl.discover_cast_speakers();
                }
                if ios_circle_button(ui, 44.0, IconKind::Eq, pal.text_dim, pal.fill_tertiary, "Equalizer").clicked() {
                    ctrl.active_sheet = ActiveSheet::Equalizer;
                }
            });
        });
        ui.add_space(6.0);
        render_page(ui, ctrl, ctx, false, pal);
    });

    // Bottom Player Bar
    if has_track {
        let bar_rect = Rect::from_min_max(
            Pos2::new(full.left() + 12.0, full.bottom() - player_h + 6.0),
            Pos2::new(full.right() - 12.0, full.bottom() - 8.0),
        );
        render_desktop_player_bar(ui, ctrl, ctx, bar_rect, now, pal);
    }
}

fn render_desktop_player_bar(
    ui: &mut Ui,
    ctrl: &mut AppController,
    ctx: &egui::Context,
    rect: Rect,
    now: f64,
    pal: &ResolvedPalette,
) {
    let Some(track) = ctrl.queue.current().cloned() else {
        return;
    };
    let cr = CornerRadius::same(16);
    ui.painter().rect_filled(rect, cr, pal.bar_bg);
    ui.painter().rect_stroke(rect, cr, Stroke::new(0.8, pal.separator), egui::StrokeKind::Inside);

    ui.scope_builder(egui::UiBuilder::new().max_rect(rect.shrink2(Vec2::new(14.0, 6.0))), |ui| {
        ui.horizontal(|ui| {
            artwork_box(ui, ctrl, ctx, track.thumbnail_url.as_deref(), Vec2::splat(48.0), 8.0, pal);
            ui.vertical(|ui| {
                if ui.add(egui::Label::new(RichText::new(&track.title).size(15.0).strong().color(pal.text)).sense(Sense::click())).clicked() {
                    ctrl.now_playing_open = true;
                }
                ui.label(RichText::new(track.artist_display()).size(13.0).color(pal.text_dim));
            });
            let liked = track.like_status == LikeStatus::Like;
            if vector_icon_button(ui, 44.0, if liked { IconKind::LikeFilled } else { IconKind::Like }, if liked { pal.accent } else { pal.text_dim }, Some(pal.fill_tertiary), "Like").clicked() {
                ctrl.toggle_like_current(LikeStatus::Like, now);
            }

            let pos_ms = ctrl.audio.state.position_ms.load(std::sync::atomic::Ordering::Relaxed);
            let dur_ms = ctrl.audio.state.duration_ms.load(std::sync::atomic::Ordering::Relaxed).max(track.duration_ms.unwrap_or(0));
            let playing = ctrl.audio.state.playing.load(std::sync::atomic::Ordering::Relaxed);
            ui.vertical(|ui| {
                ui.horizontal(|ui| {
                    if vector_icon_button(ui, 44.0, IconKind::Prev, pal.text, Some(pal.fill_tertiary), "Previous").clicked()
                        && let Some((_, restart)) = ctrl.queue.step_previous(pos_ms)
                    {
                        if restart { ctrl.seek_to_ms(0); } else { ctrl.start_current_track(); }
                    }
                    if vector_icon_button(ui, 44.0, if playing { IconKind::Pause } else { IconKind::Play }, pal.accent, Some(pal.fill_tertiary), "Play/Pause").clicked() {
                        ctrl.toggle_play_pause();
                    }
                    if vector_icon_button(ui, 44.0, IconKind::Next, pal.text, Some(pal.fill_tertiary), "Next").clicked()
                        && ctrl.queue.advance_next(true).is_some()
                    {
                        ctrl.start_current_track();
                    }
                });
                if let Some(seek_ms) = seek_slider(ui, pos_ms, dur_ms, &[], ctrl.queue.ab_loop.a_ms, ctrl.queue.ab_loop.b_ms, pal) {
                    ctrl.seek_to_ms(seek_ms);
                }
            });

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if vector_icon_button(ui, 44.0, IconKind::ChevronUp, pal.text, Some(pal.fill_tertiary), "Now Playing").clicked() {
                    ctrl.now_playing_open = true;
                }
                if crate::ui::widgets::ios_slider(ui, &mut ctrl.settings.volume, 0.0..=1.0, 96.0, pal).changed() {
                    ctrl.sync_audio_dsp(None);
                    ctrl.mark_settings_dirty();
                }
                if vector_icon_button(ui, 44.0, IconKind::Lyrics, pal.text, Some(pal.fill_tertiary), "Lyrics").clicked() {
                    ctrl.now_playing_open = true;
                    ctrl.now_playing_tab = crate::state::NowPlayingTab::Lyrics;
                }
            });
        });
    });
}

fn is_root_tab(route: &Route) -> bool {
    matches!(route, Route::Home | Route::Explore | Route::Search | Route::Library)
}

fn render_mobile_shell(
    ui: &mut Ui,
    ctrl: &mut AppController,
    ctx: &egui::Context,
    safe_main: Rect,
    has_track: bool,
    bottom_inset: f32,
    pal: &ResolvedPalette,
) {
    let tab_h = 56.0;
    let ime_open = bottom_inset > 120.0;
    let mini_h = if has_track && !ime_open { 68.0 } else { 0.0 };
    let nav_block_h = if ime_open { 0.0 } else { tab_h + bottom_inset };
    let content_bottom = (safe_main.bottom() - nav_block_h - mini_h - if ime_open { bottom_inset } else { 0.0 })
        .max(safe_main.top() + 80.0);

    let is_root = is_root_tab(&ctrl.route);
    let show_sticky_nav = !is_root || ctrl.page_scroll_y > 26.0;
    let nav_h = if show_sticky_nav { 50.0 } else { 0.0 };

    // Content Viewport (fills full width minus 16pt iOS side margins — no double header on root scroll=0)
    let content_r = Rect::from_min_max(
        Pos2::new(safe_main.left(), safe_main.top() + nav_h),
        Pos2::new(safe_main.right(), content_bottom),
    );
    ui.scope_builder(egui::UiBuilder::new().max_rect(content_r), |ui| {
        render_page(ui, ctrl, ctx, true, pal);
    });

    // iOS Frosted Inline Navigation Bar (appears on pushed routes or when root screen scrolls)
    if show_sticky_nav {
        let nav_r = Rect::from_min_max(
            safe_main.min,
            Pos2::new(safe_main.right(), safe_main.top() + nav_h),
        );
        // Extend translucent header behind status bar safe area seamlessly
        let full_hdr = Rect::from_min_max(Pos2::new(nav_r.left(), 0.0), nav_r.max);
        ui.painter().rect_filled(full_hdr, CornerRadius::ZERO, pal.glass_bg);
        ui.painter().line_segment(
            [Pos2::new(nav_r.left(), nav_r.bottom()), Pos2::new(nav_r.right(), nav_r.bottom())],
            Stroke::new(0.7, pal.separator),
        );

        ui.scope_builder(egui::UiBuilder::new().max_rect(nav_r.shrink2(Vec2::new(8.0, 2.0))), |ui| {
            ui.horizontal(|ui| {
                if !is_root {
                    let (back_r, back_resp) = ui.allocate_exact_size(Vec2::new(84.0, 44.0), Sense::click());
                    if ui.is_rect_visible(back_r) {
                        paint_icon(
                            ui.painter(),
                            Rect::from_center_size(Pos2::new(back_r.left() + 10.0, back_r.center().y), Vec2::splat(16.0)),
                            IconKind::ChevronLeft,
                            pal.accent,
                        );
                        ui.painter().text(
                            Pos2::new(back_r.left() + 24.0, back_r.center().y),
                            egui::Align2::LEFT_CENTER,
                            "Back",
                            egui::FontId::proportional(16.5),
                            pal.accent,
                        );
                    }
                    if back_resp.clicked() {
                        ctrl.bridge.haptic_feedback();
                        ctrl.handle_back();
                    }
                }

                // Centered inline title
                let title_clean = crate::fonts::sanitize_display_text(&ctrl.route_title());
                let title_max_w = if is_root { nav_r.width() - 120.0 } else { nav_r.width() - 186.0 };
                let galley = ui.painter().layout(
                    title_clean,
                    egui::FontId::proportional(16.5),
                    pal.text,
                    title_max_w.max(80.0),
                );
                // Keep to single line visually centered
                let line_pos = Pos2::new(
                    (nav_r.center().x - galley.size().x * 0.5).max(nav_r.left() + 90.0),
                    nav_r.center().y - galley.size().y.min(24.0) * 0.5,
                );
                ui.painter().galley(line_pos, galley, pal.text);

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    match &ctrl.route {
                        Route::Collection(bid) => {
                            if ios_circle_button(ui, 44.0, IconKind::Share, pal.accent, pal.fill_tertiary, "Share").clicked() {
                                ctrl.bridge.share_url(&ctrl.route_title(), &format!("https://music.youtube.com/browse/{bid}"));
                            }
                        }
                        Route::Artist(bid) => {
                            if ios_circle_button(ui, 44.0, IconKind::Share, pal.accent, pal.fill_tertiary, "Share").clicked() {
                                ctrl.bridge.share_url(&ctrl.route_title(), &format!("https://music.youtube.com/channel/{bid}"));
                            }
                        }
                        Route::Settings => {}
                        _ => {
                            if ios_circle_button(ui, 44.0, IconKind::Settings, pal.text, pal.fill_tertiary, "Settings").clicked() {
                                ctrl.navigate(Route::Settings);
                            }
                        }
                    }
                });
            });
        });
    }

    // Floating Frosted iOS Mini-Player Card (hovering cleanly above tab bar)
    if has_track && !ime_open {
        let mini_r = Rect::from_min_max(
            Pos2::new(safe_main.left() + 12.0, content_bottom + 4.0),
            Pos2::new(safe_main.right() - 12.0, content_bottom + mini_h - 6.0),
        );
        let track = ctrl.queue.current().cloned().unwrap();
        let mini_cr = CornerRadius::same(16);

        // Soft floating shadow + frosted surface + subtle specular rim
        ui.painter().rect_filled(
            mini_r.translate(Vec2::new(0.0, 5.0)),
            mini_cr,
            Color32::from_black_alpha(if pal.dark { 105 } else { 36 }),
        );
        ui.painter().rect_filled(mini_r, mini_cr, pal.bar_bg);
        ui.painter().rect_stroke(
            mini_r,
            mini_cr,
            Stroke::new(0.7, pal.separator),
            egui::StrokeKind::Inside,
        );

        ui.scope_builder(egui::UiBuilder::new().max_rect(mini_r.shrink2(Vec2::new(10.0, 4.0))), |ui| {
            ui.horizontal(|ui| {
                let body_w = (ui.available_width() - 96.0).max(120.0);
                let (body_r, body_resp) = ui.allocate_exact_size(Vec2::new(body_w, 50.0), Sense::click());
                if ui.is_rect_visible(body_r) {
                    let art_r = Rect::from_min_size(
                        Pos2::new(body_r.left(), body_r.center().y - 22.0),
                        Vec2::splat(44.0),
                    );
                    ui.scope_builder(egui::UiBuilder::new().max_rect(art_r), |ui| {
                        artwork_box(ui, ctrl, ctx, track.thumbnail_url.as_deref(), Vec2::splat(44.0), 8.0, pal);
                    });

                    let txt_left = art_r.right() + 10.0;
                    let txt_w = (body_r.right() - txt_left - 4.0).max(60.0);
                    let txt_clip = Rect::from_min_max(
                        Pos2::new(txt_left, body_r.top()),
                        Pos2::new(body_r.right() - 4.0, body_r.bottom()),
                    );
                    let cp = ui.painter().with_clip_rect(txt_clip);
                    let t_clean = crate::fonts::sanitize_display_text(&track.title);
                    let tg = cp.layout_no_wrap(
                        t_clean,
                        egui::FontId::proportional(15.0),
                        pal.text,
                    );
                    cp.galley(Pos2::new(txt_left, body_r.top() + 5.0), tg, pal.text);

                    let a_clean = crate::fonts::sanitize_display_text(&track.artist_display());
                    let ag = cp.layout_no_wrap(
                        a_clean,
                        egui::FontId::proportional(12.5),
                        pal.text_dim,
                    );
                    cp.galley(Pos2::new(txt_left, body_r.top() + 26.0), ag, pal.text_dim);
                    let _ = txt_w;
                }
                let swiped_up = ui.input(|i| {
                    i.pointer.any_released()
                        && i.pointer.press_origin().is_some_and(|p| body_r.contains(p))
                        && i.pointer.interact_pos().is_some_and(|c| c.y - body_r.center().y < -28.0)
                });
                if body_resp.clicked() || swiped_up {
                    ctrl.bridge.haptic_feedback();
                    ctrl.now_playing_open = true;
                }

                let playing = ctrl.audio.state.playing.load(std::sync::atomic::Ordering::Relaxed);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if vector_icon_button(ui, 44.0, IconKind::Next, pal.text, Some(pal.fill_tertiary), "Next").clicked() {
                        ctrl.bridge.haptic_feedback();
                        if ctrl.queue.advance_next(true).is_some() {
                            ctrl.start_current_track();
                        }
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
                        ctrl.bridge.haptic_feedback();
                        ctrl.toggle_play_pause();
                    }
                });
            });
        });

        // Subtle integrated edge progress bar inside bottom of mini-player
        let pos_ms = ctrl.audio.state.position_ms.load(std::sync::atomic::Ordering::Relaxed);
        let dur_ms = ctrl
            .audio
            .state
            .duration_ms
            .load(std::sync::atomic::Ordering::Relaxed)
            .max(track.duration_ms.unwrap_or(1))
            .max(1);
        let frac = (pos_ms as f32 / dur_ms as f32).clamp(0.0, 1.0);
        if frac > 0.0 {
            let p_left = mini_r.left() + 14.0;
            let p_w = (mini_r.width() - 28.0).max(10.0);
            let prog_bg = Rect::from_min_max(
                Pos2::new(p_left, mini_r.bottom() - 2.5),
                Pos2::new(p_left + p_w, mini_r.bottom() - 0.5),
            );
            ui.painter().rect_filled(prog_bg, CornerRadius::same(1), pal.separator);
            let prog_fg = Rect::from_min_max(
                prog_bg.min,
                Pos2::new(p_left + p_w * frac, prog_bg.bottom()),
            );
            ui.painter().rect_filled(prog_fg, CornerRadius::same(1), pal.accent);
        }
    }

    // Edge-to-Edge Frosted iOS Tab Bar (extends smoothly behind home indicator pill)
    if !ime_open {
        let nav_top = safe_main.bottom() - nav_block_h;
        let tab_bg_full = Rect::from_min_max(
            Pos2::new(safe_main.left(), nav_top),
            Pos2::new(safe_main.right(), safe_main.bottom()),
        );
        let tab_content_r = Rect::from_min_max(
            Pos2::new(safe_main.left(), nav_top),
            Pos2::new(safe_main.right(), nav_top + tab_h),
        );
        ui.painter().rect_filled(tab_bg_full, CornerRadius::ZERO, pal.glass_bg);
        ui.painter().line_segment(
            [Pos2::new(tab_bg_full.left(), tab_bg_full.top()), Pos2::new(tab_bg_full.right(), tab_bg_full.top())],
            Stroke::new(0.6, pal.separator),
        );

        ui.scope_builder(egui::UiBuilder::new().max_rect(tab_content_r), |ui| {
            ui.columns(4, |cols| {
                let items = [
                    (Route::Home, IconKind::Home, ctrl.i18n.t("settings-home")),
                    (Route::Explore, IconKind::Explore, ctrl.i18n.t("nav-explore")),
                    (Route::Search, IconKind::Search, ctrl.i18n.t("settings-search")),
                    (Route::Library, IconKind::Library, ctrl.i18n.t("nav-library")),
                ];
                for (idx, (route, icon, label)) in items.into_iter().enumerate() {
                    let active = ctrl.route == route;
                    let col = if active { pal.accent } else { pal.text_tertiary };
                    let (cell_r, resp) = cols[idx].allocate_exact_size(
                        Vec2::new(cols[idx].available_width(), tab_h),
                        Sense::click(),
                    );
                    let ir = Rect::from_center_size(
                        Pos2::new(cell_r.center().x, cell_r.top() + 20.0),
                        Vec2::splat(22.0),
                    );
                    crate::icons::paint_icon(cols[idx].painter(), ir, icon, col);
                    cols[idx].painter().text(
                        Pos2::new(cell_r.center().x, cell_r.top() + 42.0),
                        egui::Align2::CENTER_CENTER,
                        label,
                        egui::FontId::proportional(11.0),
                        col,
                    );
                    if resp.clicked() {
                        ctrl.bridge.haptic_feedback();
                        ctrl.navigate(route);
                    }
                }
            });
        });
    }
}

fn compact_toast_text(text: &str) -> String {
    let cleaned = if let Some(idx) = text.find("https://") {
        let end = text[idx..]
            .find(char::is_whitespace)
            .map(|o| idx + o)
            .unwrap_or(text.len());
        let url_part = &text[idx..end];
        let short_url = if url_part.chars().count() > 44 {
            let prefix: String = url_part.chars().take(38).collect();
            format!("{prefix}...")
        } else {
            url_part.to_string()
        };
        format!("{}{short_url}{}", &text[..idx], &text[end..])
    } else {
        text.to_string()
    };
    if cleaned.chars().count() > 140 {
        let truncated: String = cleaned.chars().take(137).collect();
        format!("{truncated}...")
    } else {
        cleaned
    }
}

fn render_toasts(
    ctx: &egui::Context,
    ctrl: &AppController,
    screen: Rect,
    mobile: bool,
    top_inset: f32,
    bottom_inset: f32,
    pal: &ResolvedPalette,
) {
    if ctrl.toasts.is_empty() {
        return;
    }
    let max_w = (screen.width() - 32.0).clamp(200.0, 400.0);
    let anchor = if mobile { egui::Align2::CENTER_TOP } else { egui::Align2::CENTER_BOTTOM };
    let offset = if mobile {
        Vec2::new(0.0, top_inset + 10.0)
    } else {
        Vec2::new(0.0, -(bottom_inset + 96.0))
    };

    egui::Area::new(egui::Id::unique("toast_overlay"))
        .anchor(anchor, offset)
        .interactable(false)
        .show(ctx, |ui| {
            ui.set_max_width(max_w);
            for t in &ctrl.toasts {
                let fill = if t.is_error {
                    Color32::from_rgba_unmultiplied(195, 42, 48, 244)
                } else {
                    pal.surface_elevated
                };
                let msg = compact_toast_text(&t.text);
                egui::Frame::NONE
                    .fill(fill)
                    .corner_radius(CornerRadius::same(22))
                    .stroke(Stroke::new(0.7, pal.separator))
                    .inner_margin(Vec2::new(16.0, 10.0))
                    .show(ui, |ui| {
                        ui.set_max_width(max_w - 32.0);
                        ui.horizontal(|ui| {
                            let badge_col = if t.is_error { Color32::WHITE } else { pal.accent };
                            let (ir, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                            crate::icons::paint_icon(
                                ui.painter(),
                                ir,
                                if t.is_error { IconKind::Close } else { IconKind::Check },
                                badge_col,
                            );
                            ui.add(
                                egui::Label::new(
                                    RichText::new(msg)
                                        .size(13.5)
                                        .strong()
                                        .color(if t.is_error { Color32::WHITE } else { pal.text }),
                                )
                                .wrap(),
                            );
                        });
                    });
                ui.add_space(6.0);
            }
        });
}
