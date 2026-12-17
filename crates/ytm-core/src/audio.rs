use crate::settings::{CrossfeedStrength, CrossfadeStyle, EqPreset, NormalizationMode, ReverbRoom};
use anyhow::{Context, Result, anyhow};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use parking_lot::Mutex;
use std::collections::VecDeque;
use std::f32::consts::PI;
use std::fs::File;
use std::io::BufReader;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{CODEC_TYPE_NULL, CODEC_TYPE_OPUS, DecoderOptions};
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

/// Exact 10 EQ center frequencies observed at 0x16a48ac in ytm-rs binary.
pub const EQ_FREQUENCIES_HZ: [f32; 10] = [
    31.25, 62.5, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];

pub fn eq_preset_gains(preset: EqPreset) -> [f32; 10] {
    match preset {
        EqPreset::Flat => [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
        EqPreset::BassBoost => [6.0, 5.0, 4.0, 2.0, 0.5, 0.0, 0.0, 0.0, 0.0, 0.0],
        EqPreset::TrebleBoost => [0.0, 0.0, 0.0, 0.0, 0.0, 0.5, 2.0, 4.0, 5.0, 6.0],
        EqPreset::Vocal => [-2.0, -2.0, -1.0, 0.0, 2.0, 3.0, 3.0, 2.0, 0.0, -1.0],
        EqPreset::Rock => [4.0, 3.0, 2.0, 0.0, -1.0, -1.0, 1.0, 2.0, 3.0, 4.0],
        EqPreset::Pop => [-1.0, 1.0, 2.0, 3.0, 2.0, 0.0, -1.0, -1.0, 1.0, 1.0],
        EqPreset::Electronic => [5.0, 4.0, 1.0, 0.0, -2.0, 0.0, 1.0, 2.0, 4.0, 5.0],
        EqPreset::Acoustic => [3.0, 3.0, 2.0, 1.0, 1.0, 1.0, 2.0, 3.0, 2.0, 2.0],
        EqPreset::Classical => [3.0, 2.0, 1.0, 0.0, 0.0, 0.0, -1.0, 1.0, 2.0, 3.0],
        EqPreset::LateNight => [5.0, 4.0, 2.0, 0.0, 0.0, 0.0, 0.0, 1.0, 3.0, 4.0],
        EqPreset::Custom => [0.0; 10],
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: [f32; 2],
    z2: [f32; 2],
}

impl Biquad {
    pub fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: [0.0; 2],
            z2: [0.0; 2],
        }
    }

    pub fn peaking(freq_hz: f32, sample_rate: f32, _q: f32, gain_db: f32) -> Self {
        if gain_db.abs() < 0.01 || freq_hz >= sample_rate * 0.45 {
            return Self::identity();
        }
        // Matches FUN_100868218 in ytm-rs binary: 1-octave bandwidth RBJ peaking EQ with asinh(0.5).
        let a = 10.0f64.powf(f64::from(gain_db) / 40.0);
        let w0 = 2.0 * std::f64::consts::PI * f64::from(freq_hz) / f64::from(sample_rate);
        let (sin_w0, cos_w0) = w0.sin_cos();
        if sin_w0.abs() < 1e-9 {
            return Self::identity();
        }
        let alpha = sin_w0 * ((0.5f64.asinh() * w0) / sin_w0).sinh();

        let b0 = 1.0 + alpha * a;
        let b1 = -2.0 * cos_w0;
        let b2 = 1.0 - alpha * a;
        let a0 = 1.0 + alpha / a;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha / a;

        Self {
            b0: (b0 / a0) as f32,
            b1: (b1 / a0) as f32,
            b2: (b2 / a0) as f32,
            a1: (a1 / a0) as f32,
            a2: (a2 / a0) as f32,
            z1: [0.0; 2],
            z2: [0.0; 2],
        }
    }

    pub fn process_sample(&mut self, ch: usize, x: f32) -> f32 {
        let y = self.b0 * x + self.z1[ch];
        self.z1[ch] = self.b1 * x - self.a1 * y + self.z2[ch];
        self.z2[ch] = self.b2 * x - self.a2 * y;
        y
    }
}

pub struct EqBank {
    bands: [Biquad; 10],
    preamp_linear: f32,
}

impl EqBank {
    pub fn new(sample_rate: f32, gains_db: [f32; 10], prevent_clipping: bool) -> Self {
        let mut bands = [Biquad::identity(); 10];
        let mut max_boost = 0.0f32;
        for (i, &freq) in EQ_FREQUENCIES_HZ.iter().enumerate() {
            let g = gains_db[i].clamp(-12.0, 12.0);
            if g > max_boost {
                max_boost = g;
            }
            bands[i] = Biquad::peaking(freq, sample_rate, 1.41, g);
        }
        let preamp_linear = if prevent_clipping && max_boost > 0.0 {
            10.0f32.powf(-max_boost / 20.0)
        } else {
            1.0
        };
        Self {
            bands,
            preamp_linear,
        }
    }

    pub fn process_frame(&mut self, mut l: f32, mut r: f32) -> (f32, f32) {
        l *= self.preamp_linear;
        r *= self.preamp_linear;
        for b in &mut self.bands {
            l = b.process_sample(0, l);
            r = b.process_sample(1, r);
        }
        (l, r)
    }
}

/// Maps normalized [0.0..=1.0] slider value to amplitude gain using logarithmic curve (60 dB dynamic range).
pub fn volume_to_linear(slider: f32, logarithmic: bool, muted: bool) -> f32 {
    if muted || slider <= 0.001 {
        return 0.0;
    }
    let s = slider.clamp(0.0, 1.0);
    if logarithmic {
        // 10^((s - 1)*60/20) = 10^((s-1)*3) smoothly mapped to 0 at s=0
        let db = (s - 1.0) * 50.0;
        10.0f32.powf(db / 20.0)
    } else {
        s
    }
}

/// Computes ReplayGain / LUFS loudness multiplier capped at +6 dB (matching settings-normalization-normal-desc).
pub fn normalization_gain(mode: NormalizationMode, track_loudness_db: Option<f32>) -> f32 {
    let target_lufs = match mode {
        NormalizationMode::Off => return 1.0,
        NormalizationMode::Normal => -14.0,
        NormalizationMode::Quiet => -20.0,
    };
    let Some(measured) = track_loudness_db else {
        return 1.0;
    };
    let delta_db = (target_lufs - measured).clamp(-24.0, 6.0);
    10.0f32.powf(delta_db / 20.0)
}

pub fn apply_stereo_controls(
    mut l: f32,
    mut r: f32,
    mono: bool,
    balance: f32,
    crossfeed: CrossfeedStrength,
) -> (f32, f32) {
    if mono {
        let m = 0.5 * (l + r);
        l = m;
        r = m;
    } else {
        let cf = match crossfeed {
            CrossfeedStrength::Off => 0.0,
            CrossfeedStrength::Light => 0.15,
            CrossfeedStrength::Medium => 0.28,
            CrossfeedStrength::Strong => 0.42,
        };
        if cf > 0.0 {
            let nl = l * (1.0 - cf) + r * cf;
            let nr = r * (1.0 - cf) + l * cf;
            l = nl;
            r = nr;
        }
    }
    let bal = balance.clamp(-1.0, 1.0);
    if bal < 0.0 {
        r *= 1.0 + bal;
    } else if bal > 0.0 {
        l *= 1.0 - bal;
    }
    (l, r)
}

pub fn soft_limit(x: f32) -> f32 {
    if x.abs() <= 0.92 {
        x
    } else {
        0.92 * x.signum() + 0.08 * (x - 0.92 * x.signum()).tanh()
    }
}

pub fn crossfade_weights(t: f32, style: CrossfadeStyle) -> (f32, f32) {
    let u = t.clamp(0.0, 1.0);
    match style {
        CrossfadeStyle::Linear => (1.0 - u, u),
        CrossfadeStyle::Smooth => {
            let theta = u * PI * 0.5;
            (theta.cos(), theta.sin())
        }
        CrossfadeStyle::BassSwap => {
            let out_w = ((1.0 - u) * 1.15).min(1.0);
            let in_w = (u * 1.15).min(1.0);
            (out_w, in_w)
        }
    }
}

#[derive(Debug, Clone)]
pub struct AudioDspConfig {
    pub volume: f32,
    pub muted: bool,
    pub logarithmic_volume: bool,
    pub normalization: NormalizationMode,
    pub track_loudness_db: Option<f32>,
    pub mono: bool,
    pub balance: f32,
    pub crossfeed: CrossfeedStrength,
    pub eq_enabled: bool,
    pub eq_bands_db: [f32; 10],
    pub eq_prevent_clipping: bool,
    pub reverb_amount: f32,
    pub reverb_room: ReverbRoom,
    pub speed: f32,
}

impl Default for AudioDspConfig {
    fn default() -> Self {
        Self {
            volume: 1.0,
            muted: false,
            logarithmic_volume: true,
            normalization: NormalizationMode::Normal,
            track_loudness_db: None,
            mono: false,
            balance: 0.0,
            crossfeed: CrossfeedStrength::Off,
            eq_enabled: false,
            eq_bands_db: [0.0; 10],
            eq_prevent_clipping: true,
            reverb_amount: 0.0,
            reverb_room: ReverbRoom::Room,
            speed: 1.0,
        }
    }
}

pub struct PlaybackState {
    pub playing: AtomicBool,
    pub position_ms: AtomicU64,
    pub duration_ms: AtomicU64,
    pub finished: AtomicBool,
    pub spectrum_bars: Mutex<[f32; 32]>,
    pub dsp: Mutex<AudioDspConfig>,
}

impl Default for PlaybackState {
    fn default() -> Self {
        Self {
            playing: AtomicBool::new(false),
            position_ms: AtomicU64::new(0),
            duration_ms: AtomicU64::new(0),
            finished: AtomicBool::new(false),
            spectrum_bars: Mutex::new([0.0; 32]),
            dsp: Mutex::new(AudioDspConfig::default()),
        }
    }
}

pub struct AudioEngine {
    pub state: Arc<PlaybackState>,
    sample_buf: Arc<Mutex<VecDeque<f32>>>,
    sample_rate: Arc<AtomicU64>,
    _stream: Option<cpal::Stream>,
}

impl AudioEngine {
    pub fn new_silent() -> Self {
        Self {
            state: Arc::new(PlaybackState::default()),
            sample_buf: Arc::new(Mutex::new(VecDeque::with_capacity(48_000 * 4))),
            sample_rate: Arc::new(AtomicU64::new(48_000)),
            _stream: None,
        }
    }

    pub fn new() -> Result<Self> {
        let state = Arc::new(PlaybackState::default());
        let sample_buf = Arc::new(Mutex::new(VecDeque::<f32>::with_capacity(48_000 * 8)));
        let sample_rate = Arc::new(AtomicU64::new(48_000));

        let host = cpal::default_host();
        let stream = match host.default_output_device() {
            Some(device) => {
                let config = device
                    .default_output_config()
                    .context("read default audio output config")?;
                let out_rate = config.sample_rate();
                let channels = config.channels() as usize;
                sample_rate.store(out_rate as u64, Ordering::Relaxed);

                let st = Arc::clone(&state);
                let buf = Arc::clone(&sample_buf);
                let mut eq = EqBank::new(out_rate as f32, [0.0; 10], true);
                let mut last_eq = [0.0f32; 10];
                let mut last_clip = true;
                let mut reverb_buf = vec![0.0f32; (out_rate as usize / 8).max(2048)];
                let mut reverb_idx = 0usize;
                let mut frames_played: u64 = 0;

                let stream_res = device.build_output_stream(
                    config.into(),
                    move |data: &mut [f32], _| {
                        let is_playing = st.playing.load(Ordering::Relaxed);
                        if !is_playing {
                            data.fill(0.0);
                            return;
                        }
                        let cfg = st.dsp.lock().clone();
                        if cfg.eq_bands_db != last_eq || cfg.eq_prevent_clipping != last_clip {
                            eq = EqBank::new(
                                out_rate as f32,
                                cfg.eq_bands_db,
                                cfg.eq_prevent_clipping,
                            );
                            last_eq = cfg.eq_bands_db;
                            last_clip = cfg.eq_prevent_clipping;
                        }

                        let vol = volume_to_linear(cfg.volume, cfg.logarithmic_volume, cfg.muted)
                            * normalization_gain(cfg.normalization, cfg.track_loudness_db);
                        let mut queue = buf.lock();
                        let mut energy = 0.0f32;
                        let mut count = 0usize;

                        for frame in data.chunks_mut(channels) {
                            let l_in = queue.pop_front().unwrap_or(0.0);
                            let r_in = queue.pop_front().unwrap_or(l_in);

                            let (mut l, mut r) = if cfg.eq_enabled {
                                eq.process_frame(l_in, r_in)
                            } else {
                                (l_in, r_in)
                            };

                            (l, r) = apply_stereo_controls(
                                l,
                                r,
                                cfg.mono,
                                cfg.balance,
                                cfg.crossfeed,
                            );

                            if cfg.reverb_amount > 0.001 && !reverb_buf.is_empty() {
                                let delay_len = match cfg.reverb_room {
                                    ReverbRoom::Room => reverb_buf.len() / 3,
                                    ReverbRoom::Hall => (reverb_buf.len() * 2) / 3,
                                    ReverbRoom::BigHall => reverb_buf.len(),
                                }
                                .max(64);
                                let tap = reverb_buf[reverb_idx % delay_len];
                                let mono = 0.5 * (l + r);
                                reverb_buf[reverb_idx % delay_len] = mono + tap * 0.48;
                                reverb_idx = reverb_idx.wrapping_add(1);
                                let wet = cfg.reverb_amount.clamp(0.0, 1.0) * 0.45;
                                l += tap * wet;
                                r += tap * wet;
                            }

                            l = soft_limit(l * vol);
                            r = soft_limit(r * vol);

                            energy += (l * l + r * r) * 0.5;
                            count += 1;

                            if channels == 1 {
                                frame[0] = 0.5 * (l + r);
                            } else {
                                frame[0] = l;
                                frame[1] = r;
                                for extra in frame.iter_mut().skip(2) {
                                    *extra = 0.0;
                                }
                            }
                            frames_played += 1;
                        }

                        if queue.is_empty() && st.duration_ms.load(Ordering::Relaxed) > 0 {
                            let pos = (frames_played * 1000) / out_rate.max(1) as u64;
                            st.position_ms.store(pos, Ordering::Relaxed);
                        } else {
                            let pos = (frames_played * 1000) / out_rate.max(1) as u64;
                            st.position_ms.store(pos, Ordering::Relaxed);
                        }

                        if count > 0 {
                            let rms = (energy / count as f32).sqrt().clamp(0.0, 1.0);
                            let mut bars = st.spectrum_bars.lock();
                            for (i, b) in bars.iter_mut().enumerate() {
                                let target = (rms * (0.6 + 0.4 * ((i as f32 * 0.4).sin().abs())))
                                    .clamp(0.0, 1.0);
                                *b = *b * 0.65 + target * 0.35;
                            }
                        }
                    },
                    |err| {
                        tracing::error!("cpal output error: {err}");
                    },
                    None,
                );
                match stream_res {
                    Ok(s) => {
                        let _ = s.play();
                        Some(s)
                    }
                    Err(e) => {
                        tracing::warn!("failed to start cpal output stream: {e}");
                        None
                    }
                }
            }
            None => None,
        };

        Ok(Self {
            state,
            sample_buf,
            sample_rate,
            _stream: stream,
        })
    }

    pub fn output_sample_rate(&self) -> u32 {
        self.sample_rate.load(Ordering::Relaxed) as u32
    }

    pub fn play_decoded_stereo(
        &self,
        interleaved_stereo: &[f32],
        in_rate: u32,
        start_ms: Option<u64>,
    ) -> Result<()> {
        let out_rate = self.output_sample_rate();
        let total_ms = if in_rate > 0 {
            ((interleaved_stereo.len() / 2) as u64 * 1000) / u64::from(in_rate)
        } else {
            0
        };
        self.state.duration_ms.store(total_ms, Ordering::Relaxed);
        let skip_frames = start_ms
            .map(|ms| ((ms * u64::from(in_rate)) / 1000) as usize)
            .unwrap_or(0)
            .min(interleaved_stereo.len() / 2);
        let slice = &interleaved_stereo[skip_frames * 2..];
        let resampled = resample_stereo_linear(slice, in_rate, out_rate);
        self.clear_buffer();
        self.state
            .position_ms
            .store(start_ms.unwrap_or(0), Ordering::Relaxed);
        self.sample_buf.lock().extend(resampled);
        self.state.playing.store(true, Ordering::Relaxed);
        Ok(())
    }

    pub fn clear_buffer(&self) {
        self.sample_buf.lock().clear();
        self.state.position_ms.store(0, Ordering::Relaxed);
        self.state.finished.store(false, Ordering::Relaxed);
    }

    pub fn decode_file_into_buffer(&self, path: &Path) -> Result<()> {
        let file = File::open(path).context("open audio file")?;
        let mss = MediaSourceStream::new(Box::new(file), Default::default());
        let mut hint = Hint::new();
        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            hint.with_extension(ext);
        }
        let probed = symphonia::default::get_probe().format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )?;
        let mut format = probed.format;
        let track = format
            .tracks()
            .iter()
            .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
            .context("no supported audio track")?;
        let track_id = track.id;
        let in_rate = track.codec_params.sample_rate.unwrap_or(44_100);
        if let (Some(n_frames), Some(sr)) =
            (track.codec_params.n_frames, track.codec_params.sample_rate)
        {
            let dur_ms = (n_frames * 1000) / sr as u64;
            self.state.duration_ms.store(dur_ms, Ordering::Relaxed);
        }
        let mut decoder = symphonia::default::get_codecs()
            .make(&track.codec_params, &DecoderOptions::default())?;
        self.clear_buffer();

        let out_rate = self.output_sample_rate();
        let mut decoded_pcm: Vec<f32> = Vec::new();
        while let Ok(packet) = format.next_packet() {
            if packet.track_id() != track_id {
                continue;
            }
            if let Ok(decoded) = decoder.decode(&packet) {
                let spec = *decoded.spec();
                let ch = spec.channels.count().max(1);
                let mut sb = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
                sb.copy_interleaved_ref(decoded);
                let samples = sb.samples();
                if ch == 1 {
                    for &s in samples {
                        decoded_pcm.push(s);
                        decoded_pcm.push(s);
                    }
                } else {
                    for frame in samples.chunks(ch) {
                        decoded_pcm.push(frame[0]);
                        decoded_pcm.push(frame[1]);
                    }
                }
            }
        }

        let resampled = resample_stereo_linear(&decoded_pcm, in_rate, out_rate);
        let mut q = self.sample_buf.lock();
        q.extend(resampled);
        self.state.playing.store(true, Ordering::Relaxed);
        Ok(())
    }

    pub fn list_output_devices() -> Vec<String> {
        let host = cpal::default_host();
        let Ok(devs) = host.output_devices() else {
            return Vec::new();
        };
        devs.map(|d| d.to_string()).collect()
    }
}

pub fn resample_stereo_linear(interleaved: &[f32], in_rate: u32, out_rate: u32) -> Vec<f32> {
    if in_rate == out_rate || interleaved.len() < 4 {
        return interleaved.to_vec();
    }
    let in_frames = interleaved.len() / 2;
    let ratio = in_rate as f64 / out_rate as f64;
    let out_frames = ((in_frames as f64) / ratio).floor() as usize;
    let mut out = Vec::with_capacity(out_frames * 2);
    for i in 0..out_frames {
        let src = i as f64 * ratio;
        let idx = (src.floor() as usize).min(in_frames.saturating_sub(2));
        let frac = (src - idx as f64) as f32;
        let l0 = interleaved[idx * 2];
        let r0 = interleaved[idx * 2 + 1];
        let l1 = interleaved[(idx + 1) * 2];
        let r1 = interleaved[(idx + 1) * 2 + 1];
        out.push(l0 + (l1 - l0) * frac);
        out.push(r0 + (r1 - r0) * frac);
    }
    out
}

pub fn play_raw_buf_probe() -> Result<()> {
    let host = cpal::default_host();
    if host.default_output_device().is_none() {
        return Err(anyhow!("audio-no-device"));
    }
    Ok(())
}

pub struct DecodedAudio {
    pub interleaved_stereo: Vec<f32>,
    pub sample_rate: u32,
    pub duration_ms: u64,
}

pub fn decode_bytes_to_stereo_pcm(bytes: &[u8], ext: &str) -> Result<DecodedAudio> {
    let cursor = std::io::Cursor::new(bytes.to_vec());
    let mss = MediaSourceStream::new(Box::new(cursor), Default::default());
    let mut hint = Hint::new();
    let effective_ext = if bytes.starts_with(b"ID3")
        || (bytes.len() >= 2 && bytes[0] == 0xFF && (bytes[1] & 0xF6) == 0xF0)
    {
        "aac"
    } else if bytes.starts_with(b"\x1aE\xdf\xa3") {
        "webm"
    } else if bytes.len() >= 8 && &bytes[4..8] == b"ftyp" {
        "m4a"
    } else {
        ext
    };
    if !effective_ext.is_empty() {
        hint.with_extension(effective_ext);
    }
    let probed = symphonia::default::get_probe().format(
        &hint,
        mss,
        &FormatOptions::default(),
        &MetadataOptions::default(),
    )?;
    let mut format = probed.format;
    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
        .context("no supported audio track")?;
    let track_id = track.id;
    let is_opus = track.codec_params.codec == CODEC_TYPE_OPUS;
    let sample_rate = if is_opus {
        48_000
    } else {
        track.codec_params.sample_rate.unwrap_or(48_000)
    };
    let mut out = Vec::new();
    if is_opus {
        let ch = track
            .codec_params
            .channels
            .map(|c| c.count())
            .unwrap_or(2)
            .clamp(1, 2);
        let mut opus = rusty_opus::OpusDecoder::new(48_000, ch)
            .map_err(|e| anyhow!("init OpusDecoder failed: {e:?}"))?;
        let mut frame_buf = vec![0.0f32; 5760 * ch];
        while let Ok(packet) = format.next_packet() {
            if packet.track_id() != track_id {
                continue;
            }
            if let Ok(samples) = opus.decode(&packet.data, 5760, &mut frame_buf) {
                if ch == 1 {
                    for &s in &frame_buf[..samples] {
                        out.push(s);
                        out.push(s);
                    }
                } else {
                    out.extend_from_slice(&frame_buf[..samples * 2]);
                }
            }
        }
    } else {
        let mut decoder = symphonia::default::get_codecs()
            .make(&track.codec_params, &DecoderOptions::default())?;
        while let Ok(packet) = format.next_packet() {
            if packet.track_id() != track_id {
                continue;
            }
            if let Ok(decoded) = decoder.decode(&packet) {
                let spec = *decoded.spec();
                let ch = spec.channels.count().max(1);
                let mut sb = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
                sb.copy_interleaved_ref(decoded);
                let samples = sb.samples();
                if ch == 1 {
                    for &s in samples {
                        out.push(s);
                        out.push(s);
                    }
                } else {
                    for frame in samples.chunks(ch) {
                        out.push(frame[0]);
                        out.push(frame[1]);
                    }
                }
            }
        }
    }
    if out.is_empty() {
        return Err(anyhow!("decoded zero audio samples"));
    }
    let duration_ms = ((out.len() / 2) as u64 * 1000) / u64::from(sample_rate.max(1));
    Ok(DecodedAudio {
        interleaved_stereo: out,
        sample_rate,
        duration_ms,
    })
}

pub fn open_local_file_with_bufreader(path: &Path) -> Result<BufReader<File>> {
    Ok(BufReader::new(File::open(path)?))
}
