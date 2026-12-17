use crate::model::{RepeatMode, Track};
use jiff::Timestamp;
use std::collections::HashMap;

/// A-B loop state inside a playing track (`a_ms <= b_ms`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AbLoopState {
    pub a_ms: Option<u64>,
    pub b_ms: Option<u64>,
}

impl AbLoopState {
    pub fn clear(&mut self) {
        self.a_ms = None;
        self.b_ms = None;
    }

    pub fn is_active(&self) -> bool {
        matches!((self.a_ms, self.b_ms), (Some(a), Some(b)) if b > a + 250)
    }

    /// Returns the loop-back target in milliseconds if playback reached point B.
    pub fn check_wrap(&self, pos_ms: u64) -> Option<u64> {
        if let (Some(a), Some(b)) = (self.a_ms, self.b_ms)
            && b > a + 250
            && pos_ms >= b
        {
            return Some(a);
        }
        None
    }
}

/// Queue state supporting Up Next, Smart Shuffle (artist-spaced round-robin), Repeat, and Undo history.
#[derive(Debug, Clone, Default)]
pub struct PlaybackQueue {
    pub items: Vec<Track>,
    pub original_order: Vec<Track>,
    pub current_index: Option<usize>,
    pub repeat: RepeatMode,
    pub smart_shuffle: bool,
    pub shuffled: bool,
    pub ab_loop: AbLoopState,
    pub undo_stack: Vec<(Vec<Track>, Option<usize>)>,
}

impl PlaybackQueue {
    pub fn current(&self) -> Option<&Track> {
        self.current_index.and_then(|i| self.items.get(i))
    }

    pub fn push_undo(&mut self) {
        self.undo_stack
            .push((self.items.clone(), self.current_index));
        if self.undo_stack.len() > 25 {
            self.undo_stack.remove(0);
        }
    }

    pub fn undo(&mut self) -> bool {
        if let Some((items, idx)) = self.undo_stack.pop() {
            self.items = items;
            self.current_index = idx;
            return true;
        }
        false
    }

    pub fn set_queue(&mut self, tracks: Vec<Track>, start_idx: usize) {
        self.push_undo();
        self.items = tracks.clone();
        self.original_order = tracks;
        self.current_index = if self.items.is_empty() {
            None
        } else {
            Some(start_idx.min(self.items.len() - 1))
        };
        self.ab_loop.clear();
    }

    pub fn play_next_track(&mut self, track: Track) {
        self.push_undo();
        let insert_at = self.current_index.map(|i| i + 1).unwrap_or(0);
        let idx = insert_at.min(self.items.len());
        self.items.insert(idx, track);
        if self.current_index.is_none() {
            self.current_index = Some(0);
        }
    }

    pub fn append_track(&mut self, track: Track) {
        self.push_undo();
        self.items.push(track);
        if self.current_index.is_none() && !self.items.is_empty() {
            self.current_index = Some(0);
        }
    }

    pub fn remove_at(&mut self, index: usize) -> Option<Track> {
        if index >= self.items.len() {
            return None;
        }
        self.push_undo();
        let removed = self.items.remove(index);
        if self.items.is_empty() {
            self.current_index = None;
        } else if let Some(cur) = self.current_index {
            if index < cur {
                self.current_index = Some(cur - 1);
            } else if index == cur {
                self.current_index = Some(cur.min(self.items.len() - 1));
            }
        }
        Some(removed)
    }

    pub fn move_item(&mut self, from: usize, to: usize) {
        if from >= self.items.len() || to >= self.items.len() || from == to {
            return;
        }
        self.push_undo();
        let item = self.items.remove(from);
        self.items.insert(to, item);
        if let Some(cur) = self.current_index {
            self.current_index = Some(if cur == from {
                to
            } else if from < cur && to >= cur {
                cur - 1
            } else if from > cur && to <= cur {
                cur + 1
            } else {
                cur
            });
        }
    }

    pub fn toggle_smart_shuffle(&mut self) {
        self.push_undo();
        if self.smart_shuffle {
            let cur_id = self.current().map(|t| t.video_id.clone());
            self.items = self.original_order.clone();
            self.smart_shuffle = false;
            self.shuffled = false;
            if let Some(vid) = cur_id {
                self.current_index = self.items.iter().position(|t| t.video_id == vid);
            }
            return;
        }

        self.original_order = self.items.clone();
        let cur_idx = self.current_index;
        let current_track = cur_idx.and_then(|i| self.items.get(i)).cloned();
        let rest: Vec<Track> = self
            .items
            .iter()
            .enumerate()
            .filter(|(i, _)| Some(*i) != cur_idx)
            .map(|(_, t)| t.clone())
            .collect();

        let interleaved = interleave_by_artist(rest);
        let mut rebuilt = Vec::with_capacity(self.items.len());
        if let Some(cur) = current_track {
            rebuilt.push(cur);
            self.current_index = Some(0);
        }
        rebuilt.extend(interleaved);
        self.items = rebuilt;
        self.smart_shuffle = true;
        self.shuffled = true;
        self.ab_loop.clear();
    }

    /// Advances to the next track index honoring RepeatMode (`One`, `All`, `Off`).
    pub fn advance_next(&mut self, manual_skip: bool) -> Option<&Track> {
        if self.items.is_empty() {
            return None;
        }
        let cur = self.current_index.unwrap_or(0);
        if self.repeat == RepeatMode::One && !manual_skip {
            return self.items.get(cur);
        }
        let next = if cur + 1 < self.items.len() {
            cur + 1
        } else if self.repeat == RepeatMode::All {
            0
        } else {
            return None;
        };
        self.current_index = Some(next);
        self.ab_loop.clear();
        self.items.get(next)
    }

    pub fn step_previous(&mut self, pos_ms: u64) -> Option<(usize, bool)> {
        if self.items.is_empty() {
            return None;
        }
        let cur = self.current_index.unwrap_or(0);
        if pos_ms > 3_500 {
            return Some((cur, true)); // Restart current track
        }
        let prev = if cur > 0 {
            cur - 1
        } else if self.repeat == RepeatMode::All {
            self.items.len() - 1
        } else {
            return Some((0, true));
        };
        self.current_index = Some(prev);
        self.ab_loop.clear();
        Some((prev, false))
    }
}

/// Spreads same-artist tracks out evenly across the queue so one artist never clusters back-to-back.
pub fn interleave_by_artist(tracks: Vec<Track>) -> Vec<Track> {
    if tracks.len() <= 2 {
        return tracks;
    }
    let mut by_artist: HashMap<String, Vec<Track>> = HashMap::new();
    let mut order: Vec<String> = Vec::new();
    for t in tracks {
        let key = t
            .artists
            .first()
            .map(|a| a.name.to_lowercase())
            .unwrap_or_else(|| "unknown".to_string());
        if !by_artist.contains_key(&key) {
            order.push(key.clone());
        }
        by_artist.entry(key).or_default().push(t);
    }
    // Sort artist buckets largest first so denser clusters are spread longest
    order.sort_by_key(|k| std::cmp::Reverse(by_artist.get(k).map(|v| v.len()).unwrap_or(0)));

    let total: usize = by_artist.values().map(Vec::len).sum();
    let mut out = Vec::with_capacity(total);
    let mut last_artist = String::new();
    while out.len() < total {
        // Pick the non-empty artist bucket with largest remaining count that isn't `last_artist`
        let mut chosen_idx: Option<usize> = None;
        let mut best_len = 0usize;
        for (i, k) in order.iter().enumerate() {
            let rem = by_artist.get(k).map(Vec::len).unwrap_or(0);
            if rem > best_len && *k != last_artist {
                best_len = rem;
                chosen_idx = Some(i);
            }
        }
        if chosen_idx.is_none() {
            chosen_idx = order
                .iter()
                .position(|k| by_artist.get(k).map(|v| !v.is_empty()).unwrap_or(false));
        }
        let Some(ci) = chosen_idx else { break };
        let key = order[ci].clone();
        if let Some(bucket) = by_artist.get_mut(&key)
            && !bucket.is_empty()
        {
            out.push(bucket.remove(0));
            last_artist = key;
        }
    }
    out
}

/// Checks Last.fm / ListenBrainz scrobble qualification (>= 30s track, played >= 50% or >= 240s).
pub fn should_scrobble(played_ms: u64, duration_ms: u64) -> bool {
    if duration_ms < 30_000 {
        return false;
    }
    let threshold_ms = (duration_ms / 2).min(240_000);
    played_ms >= threshold_ms
}

pub fn now_unix_secs() -> u64 {
    Timestamp::now().as_second().max(0) as u64
}
