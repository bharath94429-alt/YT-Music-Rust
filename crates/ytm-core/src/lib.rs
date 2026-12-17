pub mod audio;
pub mod backdrop;
pub mod cast;
pub mod downloads;
pub mod hls;
pub mod i18n;
pub mod innertube;
pub mod jam;
pub mod jsc;
pub mod lastfm;
pub mod lyrics;
pub mod model;
pub mod recognize;
pub mod remote;
pub mod scrobble;
pub mod settings;
pub mod sponsorblock;
pub mod stream;
pub mod theme;
pub mod transfer;
pub mod vault;
pub mod ytm;

pub fn core_ready() -> bool {
    true
}
