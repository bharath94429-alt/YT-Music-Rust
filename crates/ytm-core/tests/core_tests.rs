use ytm_core::audio::{Biquad, EQ_FREQUENCIES_HZ, EqBank, eq_preset_gains, normalization_gain, volume_to_linear};
use ytm_core::backdrop::{extract_palette_from_rgb, extract_wgsl_shader};
use ytm_core::hls::parse_m3u8;
use ytm_core::i18n::{I18n, LOCALES};
use ytm_core::innertube::AuthCookies;
use ytm_core::jsc::JsChallengeSolver;
use ytm_core::lastfm::{md5_hex, sign_lastfm_params};
use ytm_core::lyrics::{format_lrc, parse_lrc, parse_ttml};
use ytm_core::model::{ArtistRef, RepeatMode, SponsorSegment, Track};
use ytm_core::recognize::{build_shazam_signature_uri, compute_24_band_meter};
use ytm_core::remote::{RemoteAction, parse_http_action};
use ytm_core::settings::{EqPreset, NormalizationMode, Settings, SettingsImportError};
use ytm_core::sponsorblock::{active_skip_target, merge_overlapping_segments};
use ytm_core::theme::builtin_themes;
use ytm_core::transfer::{generate_spotify_totp, parse_spotify_playlist_url, score_track_match};
use ytm_core::ytm::{PlaybackQueue, should_scrobble};

#[test]
fn locales_and_themes_load_completely() {
    assert_eq!(LOCALES.len(), 22);
    let themes = builtin_themes();
    assert_eq!(themes.len(), 30);
    assert!(themes.iter().any(|t| t.id == "ytm-rs"));

    let i18n = I18n::new(Some("en"));
    assert_eq!(i18n.t("settings-eq-flat"), "Flat");
    let es = I18n::new(Some("es"));
    assert_eq!(es.t("settings-eq-flat"), "Plano");
}

#[test]
fn eq_presets_and_biquad_match_binary_spec() {
    assert_eq!(EQ_FREQUENCIES_HZ[0], 31.25);
    assert_eq!(EQ_FREQUENCIES_HZ[9], 16000.0);
    assert_eq!(eq_preset_gains(EqPreset::Rock), [4.0, 3.0, 2.0, 0.0, -1.0, -1.0, 1.0, 2.0, 3.0, 4.0]);
    assert_eq!(eq_preset_gains(EqPreset::LateNight), [5.0, 4.0, 2.0, 0.0, 0.0, 0.0, 0.0, 1.0, 3.0, 4.0]);

    let mut bank = EqBank::new(48_000.0, eq_preset_gains(EqPreset::BassBoost), true);
    let (l, r) = bank.process_frame(0.5, -0.5);
    assert!(l.is_finite() && r.is_finite());

    let nyquist_guard = Biquad::peaking(16_000.0, 32_000.0, 1.0, 6.0);
    let mut b = nyquist_guard;
    assert_eq!(b.process_sample(0, 0.25), 0.25);
    assert!(volume_to_linear(0.5, true, false) < 0.5);
    assert!((normalization_gain(NormalizationMode::Normal, Some(-8.0)) - 0.501187).abs() < 0.01);
}

#[test]
fn shazam_signature_and_meter_and_ejs_work() {
    let sr = 16_000.0f32;
    let samples: Vec<f32> = (0..32_000)
        .map(|i| (2.0 * std::f32::consts::PI * 440.0 * (i as f32) / sr).sin() * 0.4)
        .collect();
    let (uri, ms) = build_shazam_signature_uri(&samples).unwrap();
    assert!(uri.starts_with("data:audio/vnd.shazam.sig;base64,"));
    assert_eq!(ms, 2000);

    let meter = compute_24_band_meter(&samples, sr);
    assert!(meter.iter().any(|&v| v > 0.05));

    let solver = JsChallengeSolver::new().unwrap();
    let solved = solver
        .solve_preprocessed(
            "_result.n = x => 'N:' + x; _result.sig = x => 'S:' + x;",
            &["abc"],
            &["xyz"],
        )
        .unwrap();
    assert_eq!(solved.kind, "result");
    assert_eq!(solved.responses.len(), 2);
}

#[test]
fn lyrics_lrc_and_ttml_parse_cleanly() {
    let lrc = "[00:01.00]<00:01.00>Hel<00:01.30>lo <00:01.60>world\n[00:05.00]Line two\n";
    let res = parse_lrc(lrc, "Test");
    assert_eq!(res.lines.len(), 2);
    assert_eq!(res.lines[0].words.len(), 3);
    assert!(format_lrc(&res).contains("[00:01.00]"));

    let ttml = r#"<tt xmlns="http://www.w3.org/ns/ttml"><body><div><p begin="00:00:02.000" end="00:00:05.000"><span begin="00:00:02.000" end="00:00:03.500">Sing </span><span begin="00:00:03.500" end="00:00:05.000">now</span></p></div></body></tt>"#;
    let tres = parse_ttml(ttml, "TTML").unwrap();
    assert_eq!(tres.lines.len(), 1);
    assert_eq!(tres.lines[0].words.len(), 2);
}

#[test]
fn settings_import_export_queue_and_lastfm_md5() {
    let mut s = Settings::default();
    s.theme_id = "dracula".to_string();
    let exported = s.export_json().unwrap();
    let imported = Settings::import_json(&exported).unwrap();
    assert_eq!(imported.theme_id, "dracula");
    assert!(matches!(Settings::import_json(""), Err(SettingsImportError::Empty)));

    assert_eq!(md5_hex(b"abc"), "900150983cd24fb0d6963f7d28e17f72");
    let mut params = std::collections::BTreeMap::new();
    params.insert("api_key".into(), "k".into());
    params.insert("method".into(), "auth.getToken".into());
    assert_eq!(sign_lastfm_params(&params, "sec").len(), 32);

    let make = |id: &str, artist: &str| Track {
        video_id: id.into(),
        title: format!("Title {id}"),
        artists: vec![ArtistRef { name: artist.into(), browse_id: None }],
        ..Default::default()
    };
    let mut q = PlaybackQueue::default();
    q.set_queue(
        vec![
            make("1", "A"),
            make("2", "A"),
            make("3", "A"),
            make("4", "B"),
            make("5", "C"),
        ],
        0,
    );
    q.toggle_smart_shuffle();
    assert_eq!(q.items.len(), 5);
    q.ab_loop.a_ms = Some(1000);
    q.ab_loop.b_ms = Some(4000);
    assert_eq!(q.ab_loop.check_wrap(4100), Some(1000));
    assert!(q.advance_next(false).is_some());
    assert!(matches!(q.repeat, RepeatMode::Off));
}

#[test]
fn hls_sponsorblock_backdrop_spotify_and_remote_work() {
    let m3u8 = "#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=128000\naudio.m3u8\n";
    let pl = parse_m3u8("https://example.com/master.m3u8", m3u8).unwrap();
    assert_eq!(pl.variants.len(), 1);

    let mut segs = vec![
        SponsorSegment { start_secs: 10.0, end_secs: 20.0, category: "sponsor".into() },
        SponsorSegment { start_secs: 19.95, end_secs: 25.0, category: "sponsor".into() },
    ];
    let merged = merge_overlapping_segments(&mut segs);
    assert_eq!(merged.len(), 1);
    assert_eq!(active_skip_target(&merged, 12.0), Some(25.0));

    assert!(extract_wgsl_shader().contains("struct U {"));
    let pal = extract_palette_from_rgb(&[220, 40, 80, 30, 180, 210, 40, 40, 40, 250, 200, 40], 3);
    assert_eq!(pal.len(), 4);

    assert_eq!(
        parse_spotify_playlist_url("https://open.spotify.com/playlist/37i9dQZF1DXcBWIGoYBM5M?si=1").unwrap(),
        "37i9dQZF1DXcBWIGoYBM5M"
    );
    assert!(score_track_match("Song A", "Artist X", 180_000, "Song A", "Artist X", Some(181_000)) > 0.9);
    assert_eq!(generate_spotify_totp(b"12345678901234567890", 59).unwrap().len(), 6);
    assert_eq!(
        parse_http_action("GET /volume?v=0.45 HTTP/1.1\r\n"),
        Some(RemoteAction::Volume { value: 0.45 })
    );
    assert!(should_scrobble(120_000, 200_000));
    let auth = AuthCookies::from_cookie_header("SAPISID=abc/123; SID=xyz").unwrap();
    assert!(auth.sapisid_authorization(1700000000, "https://music.youtube.com").starts_with("SAPISIDHASH "));
}

#[test]
#[ignore = "live network stream verification"]
fn live_audio_resolve_and_decode() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let http = reqwest::Client::new();
        let mut client = ytm_core::innertube::InnertubeClient::new(http.clone());
        for vid in ["3QhajVg6SjE", "U1JLtpJTe84"] {
            let sel = client
                .resolve_audio_stream(vid, true, true, true)
                .await
                .expect("resolve_audio_stream");
            eprintln!(
                "RESOLVED {vid} itag={} opus={} hls={} len={:?} url_prefix={}",
                sel.itag,
                sel.is_opus,
                sel.is_hls,
                sel.content_length,
                &sel.url[..sel.url.len().min(80)]
            );
            let bytes = ytm_core::stream::download_audio_bytes(
                &http,
                &sel,
                if sel.is_hls { Some(sel.url.as_str()) } else { None },
                1024 * 1024,
            )
            .await
            .expect("download_audio_bytes");
            let ext = if sel.is_opus || sel.mime_type.contains("webm") {
                "webm"
            } else {
                "m4a"
            };
            let dec = ytm_core::audio::decode_bytes_to_stereo_pcm(&bytes, ext)
                .expect("decode_bytes_to_stereo_pcm");
            eprintln!(
                "DECODED {vid} sr={} samples={} dur_ms={}",
                dec.sample_rate,
                dec.interleaved_stereo.len(),
                dec.duration_ms
            );
            assert!(dec.duration_ms > 5_000);
        }
    });
}
