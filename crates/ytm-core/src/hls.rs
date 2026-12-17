use anyhow::{Result, anyhow};
use mpeg2ts_reader::demultiplex::{DemuxContext, FilterChangeset, NullPacketFilter};
use mpeg2ts_reader::packet::Packet;
use mpeg2ts_reader::pes;
use mpeg2ts_reader::psi;
use std::cell::RefCell;
use std::rc::Rc;
use url::Url;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HlsVariant {
    pub uri: String,
    pub bandwidth: u64,
    pub codecs: Option<String>,
    pub audio_group: Option<String>,
    pub is_audio_only: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HlsSegment {
    pub uri: String,
    pub duration_secs: f64,
    pub init_uri: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct HlsPlaylist {
    pub variants: Vec<HlsVariant>,
    pub segments: Vec<HlsSegment>,
    pub ended: bool,
}

/// Parses an HLS `#EXTM3U` master or media playlist and resolves relative URIs against `base_url`.
pub fn parse_m3u8(base_url: &str, body: &str) -> Result<HlsPlaylist> {
    let base = Url::parse(base_url)?;
    let mut playlist = HlsPlaylist::default();
    let mut pending_bandwidth: Option<u64> = None;
    let mut pending_codecs: Option<String> = None;
    let mut pending_audio: Option<String> = None;
    let mut pending_duration: Option<f64> = None;
    let mut current_init: Option<String> = None;

    for raw in body.lines() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix("#EXT-X-MEDIA:") {
            let attrs = parse_attr_list(rest);
            if attrs.get("TYPE").map(String::as_str) == Some("AUDIO")
                && let Some(uri) = attrs.get("URI")
                && let Ok(resolved) = base.join(uri)
            {
                playlist.variants.push(HlsVariant {
                    uri: resolved.to_string(),
                    bandwidth: 128_000,
                    codecs: attrs.get("CODECS").cloned(),
                    audio_group: attrs.get("GROUP-ID").cloned(),
                    is_audio_only: true,
                });
            }
        } else if let Some(rest) = line.strip_prefix("#EXT-X-STREAM-INF:") {
            let attrs = parse_attr_list(rest);
            pending_bandwidth = attrs.get("BANDWIDTH").and_then(|s| s.parse().ok());
            pending_codecs = attrs.get("CODECS").cloned();
            pending_audio = attrs.get("AUDIO").cloned();
        } else if let Some(rest) = line.strip_prefix("#EXT-X-MAP:") {
            let attrs = parse_attr_list(rest);
            if let Some(uri) = attrs.get("URI")
                && let Ok(resolved) = base.join(uri)
            {
                current_init = Some(resolved.to_string());
            }
        } else if let Some(rest) = line.strip_prefix("#EXTINF:") {
            let dur_str = rest.split(',').next().unwrap_or("0").trim();
            pending_duration = dur_str.parse::<f64>().ok();
        } else if line == "#EXT-X-ENDLIST" {
            playlist.ended = true;
        } else if !line.starts_with('#') {
            let resolved = base
                .join(line)
                .map(|u| u.to_string())
                .unwrap_or_else(|_| line.to_string());
            if let Some(bw) = pending_bandwidth.take() {
                playlist.variants.push(HlsVariant {
                    uri: resolved,
                    bandwidth: bw,
                    codecs: pending_codecs.take(),
                    audio_group: pending_audio.take(),
                    is_audio_only: false,
                });
            } else if let Some(dur) = pending_duration.take() {
                playlist.segments.push(HlsSegment {
                    uri: resolved,
                    duration_secs: dur,
                    init_uri: current_init.clone(),
                });
            }
        }
    }

    if playlist.variants.is_empty() && playlist.segments.is_empty() {
        return Err(anyhow!("unsupported or unfinished HLS playlist"));
    }
    Ok(playlist)
}

pub fn pick_best_audio_variant(variants: &[HlsVariant]) -> Option<&HlsVariant> {
    variants
        .iter()
        .filter(|v| v.is_audio_only)
        .max_by_key(|v| v.bandwidth)
        .or_else(|| variants.iter().max_by_key(|v| v.bandwidth))
}

fn parse_attr_list(input: &str) -> std::collections::HashMap<String, String> {
    let mut map = std::collections::HashMap::new();
    let mut i = 0usize;
    let bytes = input.as_bytes();
    while i < bytes.len() {
        while i < bytes.len() && (bytes[i] == b',' || bytes[i] == b' ') {
            i += 1;
        }
        let key_start = i;
        while i < bytes.len() && bytes[i] != b'=' {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let key = input[key_start..i].trim().to_string();
        i += 1; // skip '='
        let val = if i < bytes.len() && bytes[i] == b'"' {
            i += 1;
            let val_start = i;
            while i < bytes.len() && bytes[i] != b'"' {
                i += 1;
            }
            let s = input[val_start..i].to_string();
            if i < bytes.len() {
                i += 1;
            }
            s
        } else {
            let val_start = i;
            while i < bytes.len() && bytes[i] != b',' {
                i += 1;
            }
            input[val_start..i].trim().to_string()
        };
        map.insert(key, val);
    }
    map
}

pub struct AudioCollectContext {
    changeset: FilterChangeset<AudioTsFilter>,
    audio_out: Rc<RefCell<Vec<u8>>>,
}

impl AudioCollectContext {
    fn new(audio_out: Rc<RefCell<Vec<u8>>>) -> Self {
        Self {
            changeset: FilterChangeset::default(),
            audio_out,
        }
    }
}

mpeg2ts_reader::packet_filter_switch! {
    AudioTsFilter<AudioCollectContext> {
        Pat: mpeg2ts_reader::demultiplex::PatPacketFilter<AudioCollectContext>,
        Pmt: mpeg2ts_reader::demultiplex::PmtPacketFilter<AudioCollectContext>,
        Pes: pes::PesPacketFilter<AudioCollectContext, AdtsElementaryConsumer>,
        Null: NullPacketFilter<AudioCollectContext>,
    }
}

impl DemuxContext for AudioCollectContext {
    type F = AudioTsFilter;

    fn filter_changeset(&mut self) -> &mut FilterChangeset<Self::F> {
        &mut self.changeset
    }

    fn construct(&mut self, req: mpeg2ts_reader::demultiplex::FilterRequest<'_, '_>) -> Self::F {
        match req {
            mpeg2ts_reader::demultiplex::FilterRequest::ByPid(psi::pat::PAT_PID) => {
                AudioTsFilter::Pat(mpeg2ts_reader::demultiplex::PatPacketFilter::default())
            }
            mpeg2ts_reader::demultiplex::FilterRequest::ByPid(_) => {
                AudioTsFilter::Null(NullPacketFilter::default())
            }
            mpeg2ts_reader::demultiplex::FilterRequest::ByStream {
                stream_type,
                program_pid: _,
                pmt: _,
                stream_info: _,
            } => {
                let is_audio = matches!(
                    stream_type,
                    mpeg2ts_reader::StreamType::ADTS
                        | mpeg2ts_reader::StreamType::ISO_138183_AUDIO
                        | mpeg2ts_reader::StreamType::ISO_11172_AUDIO
                        | mpeg2ts_reader::StreamType::LATM
                );
                if is_audio {
                    AudioTsFilter::Pes(pes::PesPacketFilter::new(AdtsElementaryConsumer {
                        audio_out: Rc::clone(&self.audio_out),
                    }))
                } else {
                    AudioTsFilter::Null(NullPacketFilter::default())
                }
            }
            mpeg2ts_reader::demultiplex::FilterRequest::Pmt {
                pid,
                program_number,
            } => AudioTsFilter::Pmt(mpeg2ts_reader::demultiplex::PmtPacketFilter::new(
                pid,
                program_number,
            )),
            mpeg2ts_reader::demultiplex::FilterRequest::Nit { .. } => {
                AudioTsFilter::Null(NullPacketFilter::default())
            }
        }
    }
}

pub struct AdtsElementaryConsumer {
    audio_out: Rc<RefCell<Vec<u8>>>,
}

impl<Ctx> pes::ElementaryStreamConsumer<Ctx> for AdtsElementaryConsumer {
    fn start_stream(&mut self, _ctx: &mut Ctx) {}

    fn begin_packet(&mut self, _ctx: &mut Ctx, header: pes::PesHeader<'_>) {
        if let pes::PesContents::Parsed(Some(content)) = header.contents() {
            self.audio_out.borrow_mut().extend_from_slice(content.payload());
        }
    }

    fn continue_packet(&mut self, _ctx: &mut Ctx, data: &[u8]) {
        self.audio_out.borrow_mut().extend_from_slice(data);
    }

    fn end_packet(&mut self, _ctx: &mut Ctx) {}

    fn continuity_error(&mut self, _ctx: &mut Ctx) {}
}

/// Extracts raw elementary ADTS/MP3 audio payload bytes from an MPEG-TS segment.
pub fn demux_ts_audio(ts_bytes: &[u8]) -> Result<Vec<u8>> {
    let out = Rc::new(RefCell::new(Vec::with_capacity(ts_bytes.len())));
    let mut ctx = AudioCollectContext::new(Rc::clone(&out));
    let mut demux = mpeg2ts_reader::demultiplex::Demultiplex::new(&mut ctx);
    demux.push(&mut ctx, ts_bytes);
    let data = out.borrow().clone();
    if data.is_empty() {
        return Err(anyhow!("no audio elementary stream found in TS segment"));
    }
    Ok(data)
}

pub fn check_ts_sync(ts_bytes: &[u8]) -> bool {
    ts_bytes.len() >= Packet::SIZE && ts_bytes[0] == 0x47
}
