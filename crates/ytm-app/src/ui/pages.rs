use crate::icons::{IconKind, paint_icon};
use crate::state::{ActiveSheet, ActiveTextField, AppController, Route, SearchFilterTab};
use crate::ui::theme_apply::{ResolvedPalette, contrast_on};
use crate::ui::widgets::{
    TrackRowAction, artwork_box, ios_circle_button, ios_cta_button, ios_filter_chip, ios_group_card,
    ios_nav_row, ios_separator, ios_text_field, media_card, track_row,
};
use egui::{Align, Color32, CornerRadius, Layout, Pos2, Rect, RichText, ScrollArea, Sense, Ui, Vec2};
use ytm_core::downloads::{remove_download_item, save_downloads, save_offline_playlists};
use ytm_core::model::{BrowseCard, HomePage, HomeShelf, OfflinePlaylist, Track};

pub fn render_page(
    ui: &mut Ui,
    ctrl: &mut AppController,
    ctx: &egui::Context,
    mobile: bool,
    pal: &ResolvedPalette,
) {
    let h_pad = if mobile { 16 } else { 4 };
    let scroll_out = ScrollArea::vertical()
        .id_salt(("page_scroll", &ctrl.route))
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Frame::NONE
                .inner_margin(egui::Margin::symmetric(h_pad, 0))
                .show(ui, |ui| {
                    ui.add_space(6.0);
                    match ctrl.route.clone() {
                        Route::Home => render_home(ui, ctrl, ctx, mobile, pal),
                        Route::Explore => render_explore(ui, ctrl, ctx, mobile, pal),
                        Route::Search => render_search(ui, ctrl, ctx, mobile, pal),
                        Route::Library => render_library(ui, ctrl, ctx, mobile, pal),
                        Route::Downloads => render_downloads(ui, ctrl, ctx, mobile, pal),
                        Route::Collection(bid) => render_collection(ui, ctrl, ctx, &bid, mobile, pal),
                        Route::Artist(bid) => render_artist(ui, ctrl, ctx, &bid, mobile, pal),
                        Route::Settings => crate::ui::dialogs::render_settings_page(ui, ctrl, ctx, mobile, pal),
                    }
                    ui.add_space(28.0);
                });
        });
    ctrl.page_scroll_y = scroll_out.state.clamped_offset().y;
}

fn render_root_header(
    ui: &mut Ui,
    ctrl: &mut AppController,
    title: &str,
    mobile: bool,
    pal: &ResolvedPalette,
    show_eq_and_mic: bool,
    show_refresh: bool,
) {
    if mobile && ctrl.page_scroll_y > 26.0 {
        ui.add_space(4.0);
        return;
    }
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(title)
                .size(if mobile { 32.0 } else { 28.0 })
                .strong()
                .color(pal.text),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if mobile {
                if ios_circle_button(
                    ui,
                    44.0,
                    IconKind::Settings,
                    pal.text,
                    pal.fill_tertiary,
                    "Settings",
                )
                .clicked()
                {
                    ctrl.bridge.haptic_feedback();
                    ctrl.navigate(Route::Settings);
                }
            }
            if show_refresh
                && ios_circle_button(
                    ui,
                    44.0,
                    IconKind::Refresh,
                    pal.accent,
                    pal.fill_tertiary,
                    "Refresh",
                )
                .clicked()
            {
                ctrl.bridge.haptic_feedback();
                match ctrl.route {
                    Route::Home => ctrl.refresh_home(None),
                    Route::Explore => ctrl.refresh_explore(),
                    _ => {}
                }
            }
            if show_eq_and_mic {
                if ios_circle_button(
                    ui,
                    44.0,
                    IconKind::Mic,
                    pal.accent,
                    pal.fill_tertiary,
                    "Recognize Song",
                )
                .clicked()
                {
                    ctrl.bridge.haptic_feedback();
                    ctrl.start_recognition();
                }
                if ios_circle_button(
                    ui,
                    44.0,
                    IconKind::Eq,
                    pal.text,
                    pal.fill_tertiary,
                    "Equalizer",
                )
                .clicked()
                {
                    ctrl.bridge.haptic_feedback();
                    ctrl.active_sheet = ActiveSheet::Equalizer;
                }
            }
        });
    });
    ui.add_space(10.0);
}

fn render_home(
    ui: &mut Ui,
    ctrl: &mut AppController,
    ctx: &egui::Context,
    mobile: bool,
    pal: &ResolvedPalette,
) {
    render_root_header(ui, ctrl, &ctrl.i18n.t("settings-home"), mobile, pal, true, false);

    let Some(home) = ctrl.home.clone() else {
        if ctrl.home_loading {
            ios_loading_block(ui, &ctrl.i18n.t("ui-loading"), pal);
        } else {
            ios_group_card(ui, pal, |ui| {
                ui.label(RichText::new(ctrl.i18n.t("comment-retry")).size(15.0).color(pal.text_dim));
                ui.add_space(10.0);
                let w = ui.available_width().min(220.0);
                if ios_cta_button(ui, w, &ctrl.i18n.t("ui-try-again"), Some(IconKind::Refresh), true, pal)
                    .clicked()
                {
                    ctrl.refresh_home(None);
                }
            });
        }
        return;
    };

    render_home_body(ui, ctrl, ctx, &home, mobile, pal, true);
}

fn render_explore(
    ui: &mut Ui,
    ctrl: &mut AppController,
    ctx: &egui::Context,
    mobile: bool,
    pal: &ResolvedPalette,
) {
    render_root_header(ui, ctrl, &ctrl.i18n.t("nav-explore"), mobile, pal, false, true);
    let Some(exp) = ctrl.explore.clone() else {
        if ctrl.explore_loading {
            ios_loading_block(ui, &ctrl.i18n.t("ui-loading"), pal);
        } else {
            let w = ui.available_width().min(220.0);
            if ios_cta_button(ui, w, &ctrl.i18n.t("ui-try-again"), Some(IconKind::Refresh), true, pal)
                .clicked()
            {
                ctrl.refresh_explore();
            }
        }
        return;
    };
    render_home_body(ui, ctrl, ctx, &exp, mobile, pal, false);
}

fn ios_loading_block(ui: &mut Ui, label: &str, pal: &ResolvedPalette) {
    ios_group_card(ui, pal, |ui| {
        ui.set_min_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.spinner();
            ui.add_space(8.0);
            ui.label(RichText::new(label).size(15.0).color(pal.text_dim));
        });
    });
}

fn render_home_body(
    ui: &mut Ui,
    ctrl: &mut AppController,
    ctx: &egui::Context,
    page: &HomePage,
    mobile: bool,
    pal: &ResolvedPalette,
    allow_chip_reload: bool,
) {
    if !page.chips.is_empty() {
        ScrollArea::horizontal()
            .id_salt("home_chips")
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    for chip in &page.chips {
                        if ios_filter_chip(ui, &chip.title, chip.selected, pal).clicked() && allow_chip_reload {
                            ctrl.bridge.haptic_feedback();
                            ctrl.refresh_home(Some(chip.params.clone()));
                        }
                    }
                });
            });
        ui.add_space(14.0);
    }

    for shelf in &page.shelves {
        if ctrl.settings.hidden_home_sections.contains(&shelf.title) {
            continue;
        }
        render_shelf(ui, ctrl, ctx, shelf, mobile, pal);
        ui.add_space(22.0);
    }
}

fn render_shelf(
    ui: &mut Ui,
    ctrl: &mut AppController,
    ctx: &egui::Context,
    shelf: &HomeShelf,
    mobile: bool,
    pal: &ResolvedPalette,
) {
    if shelf.songs.is_empty() && shelf.items.is_empty() {
        return;
    }

    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            if let Some(ref strap) = shelf.strapline {
                let strap_clean = crate::fonts::sanitize_display_text(strap);
                ui.label(
                    RichText::new(strap_clean.to_uppercase())
                        .size(11.5)
                        .color(pal.text_tertiary),
                );
            }
            let title_clean = crate::fonts::sanitize_display_text(&shelf.title);
            ui.label(
                RichText::new(title_clean)
                    .size(if mobile { 21.0 } else { 22.0 })
                    .strong()
                    .color(pal.text),
            );
        });
        if let Some(ref more_id) = shelf.more_browse_id {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let (mr, mresp) = ui.allocate_exact_size(Vec2::new(72.0, 44.0), Sense::click());
                if ui.is_rect_visible(mr) {
                    let font = egui::FontId::proportional(14.5);
                    let galley = ui.painter().layout_no_wrap(ctrl.i18n.t("player-more"), font, pal.accent);
                    ui.painter().galley(
                        Pos2::new(mr.right() - 16.0 - galley.size().x, mr.center().y - galley.size().y * 0.5),
                        galley,
                        pal.accent,
                    );
                    paint_icon(
                        ui.painter(),
                        Rect::from_center_size(Pos2::new(mr.right() - 6.0, mr.center().y), Vec2::splat(13.0)),
                        IconKind::ChevronRight,
                        pal.accent,
                    );
                }
                if mresp.clicked() {
                    ctrl.navigate(Route::Collection(more_id.clone()));
                }
            });
        }
    });
    ui.add_space(8.0);

    if !shelf.songs.is_empty() {
        let cur_id = ctrl.queue.current().map(|t| t.video_id.clone()).unwrap_or_default();
        let preview_songs = if shelf.songs.len() > 6 {
            &shelf.songs[..6]
        } else {
            &shelf.songs[..]
        };
        ios_group_card(ui, pal, |ui| {
            let count = preview_songs.len();
            for (i, tr) in preview_songs.iter().enumerate() {
                let act = track_row(ui, ctrl, ctx, tr, i, tr.video_id == cur_id, mobile, pal);
                handle_track_action(ctrl, tr, shelf.songs.clone(), i, act);
                if i + 1 < count {
                    ios_separator(ui, if mobile { 66.0 } else { 96.0 }, pal);
                }
            }
        });
    }

    if !shelf.items.is_empty() {
        let is_moods = shelf
            .items
            .first()
            .is_some_and(|c| c.page_type.as_deref() == Some("MOOD_CHIP"));
        if is_moods {
            ScrollArea::horizontal()
                .id_salt(("mood_chips", &shelf.title))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        for chunk in shelf.items.chunks(2) {
                            ui.vertical(|ui| {
                                for card in chunk {
                                    if ios_filter_chip(ui, &card.title, false, pal).clicked() {
                                        ctrl.bridge.haptic_feedback();
                                        open_browse_card(ctrl, card);
                                    }
                                    ui.add_space(6.0);
                                }
                            });
                        }
                    });
                });
        } else {
            let card_w = if mobile { 158.0 } else { 178.0 };
            ScrollArea::horizontal()
                .id_salt(("shelf", &shelf.title))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        for card in &shelf.items {
                            if media_card(ui, ctrl, ctx, card, card_w, pal).clicked() {
                                ctrl.bridge.haptic_feedback();
                                open_browse_card(ctrl, card);
                            }
                            ui.add_space(4.0);
                        }
                    });
                });
        }
    }
}

pub fn open_browse_card(ctrl: &mut AppController, card: &BrowseCard) {
    if card.page_type.as_deref() == Some("MOOD_CHIP") {
        ctrl.navigate(Route::Search);
        ctrl.search_input = card.title.clone();
        ctrl.run_search(card.title.clone());
        return;
    }
    if let Some(ref vid) = card.video_id
        && !vid.is_empty()
    {
        let tr = Track {
            video_id: vid.clone(),
            title: card.title.clone(),
            playlist_id: card.playlist_id.clone(),
            thumbnail_url: card.thumbnail_url.clone(),
            ..Default::default()
        };
        ctrl.play_tracks(vec![tr], 0);
        return;
    }
    if let Some(ref bid) = card.browse_id
        && !bid.is_empty()
    {
        let is_artist = card.page_type.as_deref() == Some("MUSIC_PAGE_TYPE_ARTIST")
            || bid.starts_with("UC");
        if is_artist {
            ctrl.navigate(Route::Artist(bid.clone()));
        } else {
            ctrl.navigate(Route::Collection(bid.clone()));
        }
        return;
    }
    if let Some(ref pid) = card.playlist_id
        && !pid.is_empty()
    {
        ctrl.navigate(Route::Collection(format!("VL{pid}")));
    }
}

fn render_search(
    ui: &mut Ui,
    ctrl: &mut AppController,
    ctx: &egui::Context,
    mobile: bool,
    pal: &ResolvedPalette,
) {
    render_root_header(ui, ctrl, &ctrl.i18n.t("settings-search"), mobile, pal, false, false);

    ui.horizontal(|ui| {
        let show_cancel = ctrl.focused_field == Some(ActiveTextField::Search) || !ctrl.search_input.is_empty();
        let cancel_w = if show_cancel { 74.0 } else { 0.0 };
        let bar_w = (ui.available_width() - cancel_w).max(160.0);
        let mut submitted = false;
        ui.allocate_ui_with_layout(Vec2::new(bar_w, 46.0), Layout::top_down(Align::Min), |ui| {
            submitted = ios_text_field(
                ui,
                ctrl,
                ctx,
                ActiveTextField::Search,
                &ctrl.i18n.t("nav-search-music"),
                true,
                false,
                pal,
            );
        });
        if show_cancel {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let lbl = if ctrl.search_input.trim().is_empty() { "Cancel" } else { "Search" };
                let (br, bresp) = ui.allocate_exact_size(Vec2::new(66.0, 44.0), Sense::click());
                if ui.is_rect_visible(br) {
                    ui.painter().text(
                        br.center(),
                        egui::Align2::CENTER_CENTER,
                        lbl,
                        egui::FontId::proportional(15.5),
                        pal.accent,
                    );
                }
                if bresp.clicked() {
                    if ctrl.search_input.trim().is_empty() {
                        ctrl.focused_field = None;
                        ctrl.bridge.set_soft_keyboard(false);
                    } else {
                        ctrl.bridge.set_soft_keyboard(false);
                        submitted = true;
                    }
                }
            });
        }
        if submitted {
            let q = ctrl.search_input.clone();
            ctrl.run_search(q);
        }
    });
    ui.add_space(12.0);

    if ctrl.search_loading {
        ios_loading_block(ui, "Searching YouTube Music...", pal);
        return;
    }

    let Some(res) = ctrl.search_results.clone() else {
        // Rich empty search state (iOS Browse Categories + Recent Searches + Quick Audio Recognition)
        if !ctrl.recent_searches.is_empty() {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Recent Searches").size(18.0).strong().color(pal.text));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let (cr, resp) = ui.allocate_exact_size(Vec2::new(60.0, 44.0), Sense::click());
                    ui.painter().text(cr.center(), egui::Align2::CENTER_CENTER, "Clear", egui::FontId::proportional(14.5), pal.accent);
                    if resp.clicked() {
                        ctrl.recent_searches.clear();
                    }
                });
            });
            ui.horizontal_wrapped(|ui| {
                for recent in ctrl.recent_searches.clone() {
                    if ios_filter_chip(ui, &recent, false, pal).clicked() {
                        ctrl.search_input = recent.clone();
                        ctrl.run_search(recent);
                    }
                }
            });
            ui.add_space(16.0);
        }

        ios_group_card(ui, pal, |ui| {
            if ios_nav_row(ui, IconKind::Mic, Color32::from_rgb(10, 132, 255), "Identify a Song Nearby", None, pal).clicked() {
                ctrl.start_recognition();
            }
            ios_separator(ui, 44.0, pal);
            if ios_nav_row(ui, IconKind::Cast, Color32::from_rgb(191, 90, 242), "Local Speakers (Cast / AirPlay)", None, pal).clicked() {
                ctrl.active_sheet = ActiveSheet::Speakers;
                ctrl.discover_cast_speakers();
            }
        });
        ui.add_space(18.0);

        ui.label(RichText::new("Browse Categories").size(20.0).strong().color(pal.text));
        ui.add_space(8.0);
        let cats: [(&str, &str, Color32); 8] = [
            ("Tamil Hits", "Tamil Hits", Color32::from_rgb(200, 30, 56)),
            ("Chill Vibes", "Chill Vibes", Color32::from_rgb(14, 116, 144)),
            ("Workout", "Workout Beats", Color32::from_rgb(180, 83, 9)),
            ("Romance", "Romantic Songs", Color32::from_rgb(126, 34, 206)),
            ("Focus", "Instrumental Focus", Color32::from_rgb(21, 128, 61)),
            ("90s Classics", "90s Classics", Color32::from_rgb(67, 56, 202)),
            ("Party", "Dance Party", Color32::from_rgb(185, 28, 28)),
            ("Podcasts", "Music Podcasts", Color32::from_rgb(51, 65, 85)),
        ];
        let tile_w = ((ui.available_width() - 12.0) * 0.5).max(120.0);
        for chunk in cats.chunks(2) {
            ui.horizontal(|ui| {
                for (i, (title, query, bg)) in chunk.iter().enumerate() {
                    let (r, resp) = ui.allocate_exact_size(Vec2::new(tile_w, 72.0), Sense::click());
                    if ui.is_rect_visible(r) {
                        let fill = if resp.is_pointer_button_down_on() { bg.gamma_multiply(0.85) } else { *bg };
                        ui.painter().rect_filled(r, CornerRadius::same(14), fill);
                        let fg = contrast_on(*bg);
                        ui.painter().text(
                            Pos2::new(r.left() + 14.0, r.center().y),
                            egui::Align2::LEFT_CENTER,
                            *title,
                            egui::FontId::proportional(16.0),
                            fg,
                        );
                    }
                    if resp.clicked() {
                        ctrl.bridge.haptic_feedback();
                        ctrl.search_input = (*query).to_string();
                        ctrl.run_search((*query).to_string());
                    }
                    if i == 0 {
                        ui.add_space(12.0);
                    }
                }
            });
            ui.add_space(10.0);
        }
        return;
    };

    // Category Filter Chips above search results
    ScrollArea::horizontal().id_salt("search_filter_tabs").show(ui, |ui| {
        ui.horizontal(|ui| {
            for (tab, lbl) in [
                (SearchFilterTab::All, "All"),
                (SearchFilterTab::Songs, "Songs"),
                (SearchFilterTab::Videos, "Videos"),
                (SearchFilterTab::Albums, "Albums"),
                (SearchFilterTab::Artists, "Artists"),
                (SearchFilterTab::Playlists, "Playlists"),
            ] {
                if ios_filter_chip(ui, lbl, ctrl.search_filter_tab == tab, pal).clicked() {
                    ctrl.search_filter_tab = tab;
                }
            }
        });
    });
    ui.add_space(10.0);

    let tab = ctrl.search_filter_tab;
    let cur_id = ctrl.queue.current().map(|t| t.video_id.clone()).unwrap_or_default();

    if tab == SearchFilterTab::All {
        if let Some(ref top_tr) = res.top_track {
            ui.label(RichText::new("Top Result").size(19.0).strong().color(pal.text));
            ui.add_space(6.0);
            ios_group_card(ui, pal, |ui| {
                let act = track_row(ui, ctrl, ctx, top_tr, 0, top_tr.video_id == cur_id, mobile, pal);
                handle_track_action(ctrl, top_tr, vec![top_tr.clone()], 0, act);
            });
            ui.add_space(14.0);
        } else if let Some(ref top_card) = res.top_result {
            ui.label(RichText::new("Top Result").size(19.0).strong().color(pal.text));
            ui.add_space(6.0);
            if media_card(ui, ctrl, ctx, top_card, 168.0, pal).clicked() {
                open_browse_card(ctrl, top_card);
            }
            ui.add_space(14.0);
        }
    }

    if (tab == SearchFilterTab::All || tab == SearchFilterTab::Songs) && !res.songs.is_empty() {
        ui.label(RichText::new("Songs").size(19.0).strong().color(pal.text));
        ui.add_space(6.0);
        ios_group_card(ui, pal, |ui| {
            let count = res.songs.len();
            for (i, tr) in res.songs.iter().enumerate() {
                let act = track_row(ui, ctrl, ctx, tr, i, tr.video_id == cur_id, mobile, pal);
                handle_track_action(ctrl, tr, res.songs.clone(), i, act);
                if i + 1 < count {
                    ios_separator(ui, if mobile { 66.0 } else { 96.0 }, pal);
                }
            }
        });
        ui.add_space(14.0);
    }

    if (tab == SearchFilterTab::All || tab == SearchFilterTab::Videos)
        && !ctrl.settings.hide_videos_in_search
        && !res.videos.is_empty()
    {
        ui.label(RichText::new("Videos").size(19.0).strong().color(pal.text));
        ui.add_space(6.0);
        ios_group_card(ui, pal, |ui| {
            let count = res.videos.len();
            for (i, tr) in res.videos.iter().enumerate() {
                let act = track_row(ui, ctrl, ctx, tr, i, tr.video_id == cur_id, mobile, pal);
                handle_track_action(ctrl, tr, res.videos.clone(), i, act);
                if i + 1 < count {
                    ios_separator(ui, if mobile { 66.0 } else { 96.0 }, pal);
                }
            }
        });
        ui.add_space(14.0);
    }

    for (sec_tab, label, cards) in [
        (SearchFilterTab::Albums, "Albums", &res.albums),
        (SearchFilterTab::Artists, "Artists", &res.artists),
        (SearchFilterTab::Playlists, "Playlists", &res.playlists),
        (SearchFilterTab::Playlists, "Community Playlists", &res.community_playlists),
        (SearchFilterTab::All, "Podcasts", &res.podcasts),
    ] {
        if (tab != SearchFilterTab::All && tab != sec_tab) || cards.is_empty() {
            continue;
        }
        ui.label(RichText::new(label).size(19.0).strong().color(pal.text));
        ui.add_space(6.0);
        let card_w = if mobile { 150.0 } else { 172.0 };
        ScrollArea::horizontal()
            .id_salt(("search_cards", label))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    for card in cards {
                        if media_card(ui, ctrl, ctx, card, card_w, pal).clicked() {
                            open_browse_card(ctrl, card);
                        }
                        ui.add_space(4.0);
                    }
                });
            });
        ui.add_space(12.0);
    }
}

fn render_library(
    ui: &mut Ui,
    ctrl: &mut AppController,
    ctx: &egui::Context,
    mobile: bool,
    pal: &ResolvedPalette,
) {
    render_root_header(ui, ctrl, &ctrl.i18n.t("nav-library"), mobile, pal, false, false);

    let dl_badge = if ctrl.downloads.is_empty() {
        None
    } else {
        Some(format!("{}", ctrl.downloads.len()))
    };
    let acc_badge = if ctrl.account.signed_in {
        ctrl.account.account_name.clone()
    } else {
        Some("Sign in".to_string())
    };

    ios_group_card(ui, pal, |ui| {
        if ios_nav_row(ui, IconKind::LikeFilled, Color32::from_rgb(250, 45, 72), "Liked Music", None, pal).clicked() {
            ctrl.navigate(Route::Collection("VLLM".to_string()));
        }
        ios_separator(ui, 44.0, pal);
        if ios_nav_row(
            ui,
            IconKind::Download,
            Color32::from_rgb(94, 92, 230),
            &ctrl.i18n.t("settings-downloads"),
            dl_badge.as_deref(),
            pal,
        )
        .clicked()
        {
            ctrl.navigate(Route::Downloads);
        }
        ios_separator(ui, 44.0, pal);
        if ios_nav_row(
            ui,
            IconKind::Transfer,
            Color32::from_rgb(48, 209, 88),
            &ctrl.i18n.t("transfer-title"),
            None,
            pal,
        )
        .clicked()
        {
            ctrl.active_sheet = ActiveSheet::Transfer;
        }
        ios_separator(ui, 44.0, pal);
        if ios_nav_row(
            ui,
            IconKind::Mic,
            Color32::from_rgb(10, 132, 255),
            "Recognize Song",
            None,
            pal,
        )
        .clicked()
        {
            ctrl.start_recognition();
        }
        ios_separator(ui, 44.0, pal);
        if ios_nav_row(
            ui,
            IconKind::Person,
            Color32::from_rgb(255, 149, 0),
            &ctrl.i18n.t("settings-account"),
            acc_badge.as_deref(),
            pal,
        )
        .clicked()
        {
            if ctrl.bridge.is_android() && !ctrl.account.signed_in {
                ctrl.bridge
                    .open_login_webview(crate::bridge::LoginKind::YouTubeMusic, Some("https://music.youtube.com/"));
            } else {
                ctrl.active_sheet = ActiveSheet::Account;
            }
        }
        ios_separator(ui, 44.0, pal);
        if ios_nav_row(
            ui,
            IconKind::Settings,
            Color32::from_rgb(99, 99, 102),
            &ctrl.i18n.t("settings-title"),
            None,
            pal,
        )
        .clicked()
        {
            ctrl.navigate(Route::Settings);
        }
    });
    ui.add_space(18.0);

    if !ctrl.offline_playlists.is_empty() {
        ui.label(RichText::new("Offline Playlists").size(20.0).strong().color(pal.text));
        ui.add_space(8.0);
        ios_group_card(ui, pal, |ui| {
            let list = ctrl.offline_playlists.clone();
            for (idx, pl) in list.iter().enumerate() {
                let cnt = format!("{} tracks", pl.video_ids.len());
                if ios_nav_row(ui, IconKind::Library, pal.accent, &pl.title, Some(&cnt), pal).clicked() {
                    ctrl.navigate(Route::Collection(pl.playlist_id.clone()));
                }
                if idx + 1 < list.len() {
                    ios_separator(ui, 44.0, pal);
                }
            }
        });
        ui.add_space(18.0);
    }

    if ctrl.downloads.is_empty() {
        ios_group_card(ui, pal, |ui| {
            ui.set_min_width(ui.available_width());
            ui.vertical_centered(|ui| {
                ui.add_space(12.0);
                ui.label(RichText::new(ctrl.i18n.t("nav-no-downloads")).size(15.0).color(pal.text_dim));
                ui.add_space(12.0);
            });
        });
    } else {
        ui.label(RichText::new("Downloaded Songs").size(20.0).strong().color(pal.text));
        ui.add_space(8.0);
        let tracks: Vec<Track> = ctrl
            .downloads
            .iter()
            .map(|d| Track {
                video_id: d.video_id.clone(),
                title: d.title.clone(),
                artists: vec![ytm_core::model::ArtistRef {
                    name: d.artist.clone(),
                    browse_id: None,
                }],
                duration_ms: d.duration_ms,
                local_path: Some(d.file_path.clone()),
                explicit: d.explicit,
                ..Default::default()
            })
            .collect();
        let cur_id = ctrl.queue.current().map(|t| t.video_id.clone()).unwrap_or_default();
        ios_group_card(ui, pal, |ui| {
            let n = tracks.len();
            for (i, tr) in tracks.iter().enumerate() {
                let act = track_row(ui, ctrl, ctx, tr, i, tr.video_id == cur_id, mobile, pal);
                handle_track_action(ctrl, tr, tracks.clone(), i, act);
                if i + 1 < n {
                    ios_separator(ui, if mobile { 66.0 } else { 96.0 }, pal);
                }
            }
        });
    }
}

fn render_downloads(
    ui: &mut Ui,
    ctrl: &mut AppController,
    ctx: &egui::Context,
    mobile: bool,
    pal: &ResolvedPalette,
) {
    ui.label(
        RichText::new(format!("{} files saved offline", ctrl.downloads.len()))
            .size(14.5)
            .color(pal.text_dim),
    );
    ui.add_space(10.0);
    if ctrl.downloads.is_empty() {
        ios_group_card(ui, pal, |ui| {
            ui.set_min_width(ui.available_width());
            ui.vertical_centered(|ui| {
                ui.add_space(16.0);
                ui.label(RichText::new(ctrl.i18n.t("nav-no-downloads")).size(15.5).color(pal.text_dim));
                ui.add_space(16.0);
            });
        });
        return;
    }

    let items = ctrl.downloads.clone();
    let tracks: Vec<Track> = items
        .iter()
        .map(|d| Track {
            video_id: d.video_id.clone(),
            title: d.title.clone(),
            artists: vec![ytm_core::model::ArtistRef {
                name: d.artist.clone(),
                browse_id: None,
            }],
            duration_ms: d.duration_ms,
            local_path: Some(d.file_path.clone()),
            explicit: d.explicit,
            ..Default::default()
        })
        .collect();

    let cur_id = ctrl.queue.current().map(|t| t.video_id.clone()).unwrap_or_default();
    ios_group_card(ui, pal, |ui| {
        let count = items.len();
        for (i, item) in items.iter().enumerate() {
            ui.horizontal(|ui| {
                let row_w = (ui.available_width() - 50.0).max(160.0);
                ui.allocate_ui_with_layout(Vec2::new(row_w, 64.0), Layout::top_down(Align::Min), |ui| {
                    let tr = &tracks[i];
                    let act = track_row(ui, ctrl, ctx, tr, i, tr.video_id == cur_id, mobile, pal);
                    handle_track_action(ctrl, tr, tracks.clone(), i, act);
                });
                if ios_circle_button(
                    ui,
                    44.0,
                    IconKind::Trash,
                    Color32::from_rgb(255, 69, 58),
                    pal.fill_tertiary,
                    "Delete",
                )
                .clicked()
                {
                    if let Some(pos) = ctrl.downloads.iter().position(|x| x.video_id == item.video_id) {
                        let removed = ctrl.downloads.remove(pos);
                        let _ = remove_download_item(&removed);
                        let _ = save_downloads(&ctrl.bridge.data_dir().join("downloads.json"), &ctrl.downloads);
                    }
                }
            });
            if i + 1 < count {
                ios_separator(ui, 64.0, pal);
            }
        }
    });
}

fn render_collection(
    ui: &mut Ui,
    ctrl: &mut AppController,
    ctx: &egui::Context,
    browse_id: &str,
    mobile: bool,
    pal: &ResolvedPalette,
) {
    let Some(col) = ctrl.collections.get(browse_id).cloned() else {
        ios_loading_block(ui, "Loading playlist...", pal);
        return;
    };

    // Apple Music Editorial Hero Header
    if mobile {
        ui.vertical_centered(|ui| {
            let art_sz = 216.0;
            artwork_box(
                ui,
                ctrl,
                ctx,
                col.thumbnail_url.as_deref(),
                Vec2::splat(art_sz),
                16.0,
                pal,
            );
            ui.add_space(14.0);
            let t_clean = crate::fonts::sanitize_display_text(&col.title);
            ui.label(RichText::new(t_clean).size(22.0).strong().color(pal.text));
            if !col.subtitle.is_empty() {
                let s_clean = crate::fonts::sanitize_display_text(&col.subtitle);
                ui.add_space(2.0);
                ui.label(RichText::new(s_clean).size(15.0).color(pal.accent));
            }
            ui.label(
                RichText::new(format!("{} songs", col.tracks.len()))
                    .size(13.0)
                    .color(pal.text_tertiary),
            );
            ui.add_space(14.0);
        });

        let col_w = ((ui.available_width() - 12.0) * 0.5).max(110.0);
        ui.horizontal(|ui| {
            if ios_cta_button(ui, col_w, "Play", Some(IconKind::Play), true, pal).clicked()
                && !col.tracks.is_empty()
            {
                ctrl.bridge.haptic_feedback();
                ctrl.play_tracks(col.tracks.clone(), 0);
            }
            ui.add_space(12.0);
            if ios_cta_button(ui, col_w, "Shuffle", Some(IconKind::Shuffle), false, pal).clicked()
                && !col.tracks.is_empty()
            {
                ctrl.bridge.haptic_feedback();
                ctrl.queue.set_queue(col.tracks.clone(), 0);
                ctrl.queue.toggle_smart_shuffle();
                ctrl.start_current_track();
            }
        });
        ui.add_space(8.0);
        let pid = col.playlist_id.clone().unwrap_or_else(|| col.browse_id.clone());
        let is_kept = ctrl.offline_playlists.iter().any(|p| p.playlist_id == pid);
        let keep_lbl = if is_kept {
            "Saved Offline".to_string()
        } else {
            ctrl.i18n.t("ui-keep-downloaded")
        };
        ui.vertical_centered(|ui| {
            if ios_filter_chip(ui, &keep_lbl, is_kept, pal).clicked() {
                toggle_keep_offline(ctrl, &col, pid, is_kept);
            }
        });
    } else {
        ui.horizontal(|ui| {
            artwork_box(
                ui,
                ctrl,
                ctx,
                col.thumbnail_url.as_deref(),
                Vec2::splat(160.0),
                14.0,
                pal,
            );
            ui.add_space(18.0);
            ui.vertical(|ui| {
                let t_clean = crate::fonts::sanitize_display_text(&col.title);
                ui.label(RichText::new(t_clean).size(26.0).strong().color(pal.text));
                if !col.subtitle.is_empty() {
                    ui.label(RichText::new(&col.subtitle).size(15.0).color(pal.accent));
                }
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if ios_cta_button(ui, 130.0, "Play", Some(IconKind::Play), true, pal).clicked()
                        && !col.tracks.is_empty()
                    {
                        ctrl.play_tracks(col.tracks.clone(), 0);
                    }
                    ui.add_space(10.0);
                    if ios_cta_button(ui, 140.0, "Shuffle", Some(IconKind::Shuffle), false, pal).clicked()
                        && !col.tracks.is_empty()
                    {
                        ctrl.queue.set_queue(col.tracks.clone(), 0);
                        ctrl.queue.toggle_smart_shuffle();
                        ctrl.start_current_track();
                    }
                    let pid = col.playlist_id.clone().unwrap_or_else(|| col.browse_id.clone());
                    let is_kept = ctrl.offline_playlists.iter().any(|p| p.playlist_id == pid);
                    let keep_lbl = if is_kept {
                        "Saved Offline".to_string()
                    } else {
                        ctrl.i18n.t("ui-keep-downloaded")
                    };
                    ui.add_space(10.0);
                    if ios_filter_chip(ui, &keep_lbl, is_kept, pal).clicked() {
                        toggle_keep_offline(ctrl, &col, pid, is_kept);
                    }
                });
            });
        });
    }

    ui.add_space(16.0);
    let cur_id = ctrl.queue.current().map(|t| t.video_id.clone()).unwrap_or_default();
    ios_group_card(ui, pal, |ui| {
        let count = col.tracks.len();
        for (i, tr) in col.tracks.iter().enumerate() {
            let act = track_row(ui, ctrl, ctx, tr, i, tr.video_id == cur_id, mobile, pal);
            handle_track_action(ctrl, tr, col.tracks.clone(), i, act);
            if i + 1 < count {
                ios_separator(ui, if mobile { 66.0 } else { 96.0 }, pal);
            }
        }
    });
}

fn toggle_keep_offline(
    ctrl: &mut AppController,
    col: &ytm_core::model::CollectionPage,
    pid: String,
    is_kept: bool,
) {
    if is_kept {
        ctrl.offline_playlists.retain(|p| p.playlist_id != pid);
    } else {
        ctrl.offline_playlists.push(OfflinePlaylist {
            playlist_id: pid,
            title: col.title.clone(),
            thumbnail_url: col.thumbnail_url.clone(),
            video_ids: col.tracks.iter().map(|t| t.video_id.clone()).collect(),
        });
        for tr in &col.tracks {
            ctrl.download_track(tr.clone());
        }
    }
    let _ = save_offline_playlists(
        &ctrl.bridge.data_dir().join("offline_playlists.json"),
        &ctrl.offline_playlists,
    );
}

fn render_artist(
    ui: &mut Ui,
    ctrl: &mut AppController,
    ctx: &egui::Context,
    browse_id: &str,
    mobile: bool,
    pal: &ResolvedPalette,
) {
    let Some(art) = ctrl.artists.get(browse_id).cloned() else {
        ios_loading_block(ui, "Loading artist...", pal);
        return;
    };

    if mobile {
        ui.vertical_centered(|ui| {
            artwork_box(
                ui,
                ctrl,
                ctx,
                art.thumbnail_url.as_deref(),
                Vec2::splat(180.0),
                90.0,
                pal,
            );
            ui.add_space(12.0);
            ui.label(RichText::new(&art.name).size(24.0).strong().color(pal.text));
            if let Some(ref subs) = art.subscriber_count {
                ui.label(RichText::new(subs).size(14.0).color(pal.text_dim));
            }
            if let Some(ref m) = art.monthly_listeners {
                ui.label(RichText::new(m).size(13.5).color(pal.text_tertiary));
            }
            ui.add_space(12.0);
            if !art.top_songs.is_empty()
                && ios_cta_button(ui, ui.available_width().min(280.0), "Play Top Songs", Some(IconKind::Play), true, pal)
                    .clicked()
            {
                ctrl.bridge.haptic_feedback();
                ctrl.play_tracks(art.top_songs.clone(), 0);
            }
        });
    } else {
        ui.horizontal(|ui| {
            artwork_box(ui, ctrl, ctx, art.thumbnail_url.as_deref(), Vec2::splat(144.0), 72.0, pal);
            ui.add_space(16.0);
            ui.vertical(|ui| {
                ui.label(RichText::new(&art.name).size(28.0).strong().color(pal.text));
                if let Some(ref subs) = art.subscriber_count {
                    ui.label(RichText::new(subs).size(14.5).color(pal.text_dim));
                }
                if let Some(ref m) = art.monthly_listeners {
                    ui.label(RichText::new(m).size(13.5).color(pal.text_tertiary));
                }
                ui.add_space(10.0);
                if ios_cta_button(ui, 180.0, "Play Top Songs", Some(IconKind::Play), true, pal).clicked()
                    && !art.top_songs.is_empty()
                {
                    ctrl.play_tracks(art.top_songs.clone(), 0);
                }
            });
        });
    }

    if let Some(ref desc) = art.description
        && !desc.is_empty()
    {
        ui.add_space(12.0);
        ios_group_card(ui, pal, |ui| {
            ui.add(egui::Label::new(RichText::new(desc).size(14.0).color(pal.text_dim)).wrap());
        });
    }
    ui.add_space(18.0);

    if !art.top_songs.is_empty() {
        ui.label(RichText::new("Top Songs").size(20.0).strong().color(pal.text));
        ui.add_space(8.0);
        let cur_id = ctrl.queue.current().map(|t| t.video_id.clone()).unwrap_or_default();
        ios_group_card(ui, pal, |ui| {
            let n = art.top_songs.len();
            for (i, tr) in art.top_songs.iter().enumerate() {
                let act = track_row(ui, ctrl, ctx, tr, i, tr.video_id == cur_id, mobile, pal);
                handle_track_action(ctrl, tr, art.top_songs.clone(), i, act);
                if i + 1 < n {
                    ios_separator(ui, if mobile { 66.0 } else { 96.0 }, pal);
                }
            }
        });
        ui.add_space(18.0);
    }

    for shelf in &art.shelves {
        render_shelf(ui, ctrl, ctx, shelf, mobile, pal);
        ui.add_space(16.0);
    }
}

pub fn handle_track_action(
    ctrl: &mut AppController,
    tr: &Track,
    list: Vec<Track>,
    idx: usize,
    action: TrackRowAction,
) {
    match action {
        TrackRowAction::Play => {
            ctrl.bridge.haptic_feedback();
            ctrl.play_tracks(list, idx);
        }
        TrackRowAction::Download => {
            ctrl.bridge.haptic_feedback();
            ctrl.download_track(tr.clone());
        }
        TrackRowAction::AddNext => {
            ctrl.bridge.haptic_feedback();
            ctrl.queue.play_next_track(tr.clone());
        }
        TrackRowAction::MoreMenu => {
            ctrl.open_track_actions(tr.clone(), list, idx);
        }
        TrackRowAction::None => {}
    }
}

pub fn draw_logo_badge(ui: &mut Ui, pal: &ResolvedPalette) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), 13.0, pal.accent);
    paint_icon(
        ui.painter(),
        Rect::from_center_size(rect.center(), Vec2::splat(14.0)),
        IconKind::Play,
        pal.on_accent,
    );
}
