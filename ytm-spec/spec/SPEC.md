# ytm-rs Core & Android Parity Specification

1. **Localization & Themes (`ytm_core::{i18n, theme}`)**
   - Embeds all 22 Fluent `.ftl` locale bundles (`en`, `ar`, `de`, `es`, `fr`, `he`, `hi`, `id`, `it`, `ja`, `ko`, `nl`, `pl`, `pt-BR`, `pt-PT`, `ru`, `th`, `tr`, `uk`, `vi`, `zh-CN`, `zh-TW`), including RTL flags for `ar` and `he`.
   - Embeds all 30 built-in JSON themes (`ad-nextgen` .. `ytm-rs`) and exact Kawarp GLSL/WGSL shader source.

2. **10-Band Equalizer & Audio DSP (`ytm_core::audio`)**
   - Center frequencies `[31.25, 62.5, 125, 250, 500, 1000, 2000, 4000, 8000, 16000]` Hz.
   - Exact RBJ peaking biquad (`alpha = sin(w0) * sinh(asinh(0.5) * w0 / sin(w0))`, bypassed when `freq >= sample_rate * 0.45`).
   - Exact 10 built-in preset dB curves recovered from shipped `ytm-rs` v0.4.2 (`Flat`, `BassBoost`, `TrebleBoost`, `Vocal`, `Rock`, `Pop`, `Electronic`, `Acoustic`, `Classical`, `LateNight`).

3. **Lyrics, SponsorBlock, Shazam, Scrobbling & Queue (`ytm_core::{lyrics, sponsorblock, recognize, lastfm, ytm}`)**
   - Standard LRC + enhanced word-timed LRC + Apple Music/TTML syllable parser and LRC formatter.
   - SponsorBlock interval merge (`gap <= 0.1s`) and skip target lookup across `music_offtopic`, `sponsor`, `selfpromo`, `interaction`.
   - Shazam acoustic signature (`data:audio/vnd.shazam.sig;base64,...`, CRC-32, 16 kHz 2048-FFT) and 24-band log spectrum meter (`60 Hz..min(sr/2, 12000 Hz)`).
   - Smart shuffle artist-spaced interleaving, A-B loop wrapping, Last.fm RFC 1321 MD5 signing, and scrobble threshold evaluation.
