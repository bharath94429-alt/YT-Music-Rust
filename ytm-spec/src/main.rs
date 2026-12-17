use ytm_core::audio::{EQ_FREQUENCIES_HZ, eq_preset_gains};
use ytm_core::i18n::{I18n, LOCALES};
use ytm_core::lyrics::{format_lrc, parse_lrc};
use ytm_core::model::SponsorSegment;
use ytm_core::recognize::build_shazam_signature_uri;
use ytm_core::settings::EqPreset;
use ytm_core::sponsorblock::{active_skip_target, merge_overlapping_segments};
use ytm_core::theme::builtin_themes;

fn main() {
    let mut args = std::env::args().skip(1);
    let Some(cmd) = args.next() else {
        eprintln!("usage: ytm-spec <eq-presets|locales-themes|lyrics-lrc|sponsorblock|shazam-sig>");
        std::process::exit(2);
    };

    match cmd.as_str() {
        "eq-presets" => {
            println!("freqs={:?}", EQ_FREQUENCIES_HZ);
            for (name, p) in [
                ("Flat", EqPreset::Flat),
                ("BassBoost", EqPreset::BassBoost),
                ("Rock", EqPreset::Rock),
                ("LateNight", EqPreset::LateNight),
            ] {
                println!("{name}={:?}", eq_preset_gains(p));
            }
        }
        "locales-themes" => {
            let en = I18n::new(Some("en"));
            let es = I18n::new(Some("es"));
            println!(
                "locales={} themes={} en_flat={} es_flat={}",
                LOCALES.len(),
                builtin_themes().len(),
                en.t("settings-eq-flat"),
                es.t("settings-eq-flat")
            );
        }
        "lyrics-lrc" => {
            let sample = "[00:01.00]<00:01.00>Hel<00:01.50>lo\n[00:04.00]World\n";
            let res = parse_lrc(sample, "Spec");
            println!("lines={} words0={}", res.lines.len(), res.lines[0].words.len());
            print!("{}", format_lrc(&res));
        }
        "sponsorblock" => {
            let mut segs = vec![
                SponsorSegment { start_secs: 10.0, end_secs: 15.0, category: "sponsor".into() },
                SponsorSegment { start_secs: 14.95, end_secs: 20.0, category: "sponsor".into() },
            ];
            let merged = merge_overlapping_segments(&mut segs);
            println!("merged={} skip={:?}", merged.len(), active_skip_target(&merged, 12.0));
        }
        "shazam-sig" => {
            let samples = vec![0.25f32; 16_000];
            let (uri, ms) = build_shazam_signature_uri(&samples).expect("valid sig");
            println!("prefix={} ms={}", &uri[..32], ms);
        }
        other => {
            eprintln!("unknown subcommand: {other}");
            std::process::exit(2);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_contracts_hold() {
        assert_eq!(LOCALES.len(), 22);
        assert_eq!(builtin_themes().len(), 30);
        assert_eq!(eq_preset_gains(EqPreset::Rock)[0], 4.0);
        let (uri, ms) = build_shazam_signature_uri(&vec![0.1f32; 16_000]).unwrap();
        assert!(uri.starts_with("data:audio/vnd.shazam.sig;base64,"));
        assert_eq!(ms, 1000);
    }
}
