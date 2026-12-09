use serde_json::Value;

use crate::follow::Playing;

/// A jump of the picture beyond what time explains: a seek, or a stream that skipped.
const JUMP: i64 = 1_000;

/// The app's own player, from its `mpv` events (the same on desktop and from Media3).
#[derive(Debug, Default)]
pub struct Local {
    time: Option<f64>,
    absolute: Option<i64>,
    at: i64,
    paused: bool,
    cache_start: Option<f64>,
    cache_end: Option<f64>,
}

impl Local {
    /// One `mpv` event received at `now`; true when the picture's position or the pause changed.
    pub fn event(&mut self, event: &Value, now: i64) -> bool {
        match event["event"].as_str() {
            Some("file-loaded" | "end-file") => {
                self.forget();
                true
            }
            Some("property") => {
                let value = &event["value"];
                match event["name"].as_str() {
                    Some("time-pos") => {
                        self.time = value.as_f64();
                        self.absolute = event["absolute"].as_i64();
                        self.at = now;
                        true
                    }
                    Some("pause") => {
                        let paused = value.as_bool() == Some(true);
                        let changed = paused != self.paused;
                        if changed && let Some(absolute) = self.playing().absolute_at(now, 1.0) {
                            self.absolute = Some(absolute);
                            self.at = now;
                        }
                        self.paused = paused;
                        changed
                    }
                    Some("cache-start") => {
                        self.cache_start = value.as_f64();
                        false
                    }
                    Some("demuxer-cache-time") => {
                        self.cache_end = value.as_f64();
                        false
                    }
                    _ => false,
                }
            }
            _ => false,
        }
    }

    /// Another stream starts: nothing of the last one holds.
    pub fn forget(&mut self) {
        self.time = None;
        self.absolute = None;
        self.cache_start = None;
        self.cache_end = None;
    }

    #[must_use]
    pub fn playing(&self) -> Playing {
        let reach = match (self.absolute, self.time, self.cache_start, self.cache_end) {
            (Some(absolute), Some(time), Some(start), Some(end)) if end > start => {
                Some((absolute.saturating_sub(((time - start) * 1000.0) as i64), absolute.saturating_add(((end - time) * 1000.0) as i64)))
            }
            _ => None,
        };
        Playing { absolute: self.absolute, at: self.at, paused: self.paused, reach }
    }
}

/// Whether the picture jumped between two reports, at normal speed.
#[must_use]
pub fn jumped(before: &Playing, after: &Playing) -> bool {
    match (before.absolute_at(after.at, 1.0), after.absolute) {
        (Some(expected), Some(absolute)) => absolute.saturating_sub(expected).saturating_abs() > JUMP,
        (None, None) => false,
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn property(name: &str, value: Value) -> Value {
        json!({ "event": "property", "name": name, "value": value })
    }

    #[test]
    fn the_position_and_the_cache_come_from_the_events() {
        let mut local = Local::default();
        assert!(!local.event(&property("cache-start", json!(2.0)), 0));
        assert!(!local.event(&property("demuxer-cache-time", json!(30.0)), 0));
        assert!(local.event(&json!({ "event": "property", "name": "time-pos", "value": 20.0, "absolute": 1_000_000 }), 500));
        assert_eq!(
            local.playing(),
            Playing { absolute: Some(1_000_000), at: 500, paused: false, reach: Some((982_000, 1_010_000)) }
        );
    }

    #[test]
    fn a_stream_without_a_broadcaster_clock_has_no_position() {
        let mut local = Local::default();
        local.event(&property("time-pos", json!(20.0)), 0);
        assert_eq!(local.playing().absolute, None);
        assert_eq!(local.playing().reach, None);
    }

    #[test]
    fn a_pause_holds_the_position_where_it_stopped() {
        let mut local = Local::default();
        local.event(&json!({ "event": "property", "name": "time-pos", "value": 1.0, "absolute": 1_000_000 }), 0);
        assert!(local.event(&property("pause", json!(true)), 400));
        assert!(!local.event(&property("pause", json!(true)), 500));
        let playing = local.playing();
        assert!(playing.paused);
        assert_eq!(playing.absolute_at(9_000, 1.0), Some(1_000_400));
    }

    #[test]
    fn another_file_forgets_the_last_one() {
        let mut local = Local::default();
        local.event(&property("pause", json!(true)), 0);
        local.event(&json!({ "event": "property", "name": "time-pos", "value": 1.0, "absolute": 1_000_000 }), 0);
        assert!(local.event(&json!({ "event": "file-loaded" }), 10));
        assert_eq!(local.playing(), Playing { absolute: None, at: 0, paused: true, reach: None });
        assert!(!local.event(&json!({ "event": "playback-restart" }), 10));
    }

    #[test]
    fn a_jump_is_beyond_what_time_explains() {
        let at = |absolute, at| Playing { absolute: Some(absolute), at, paused: false, reach: None };
        assert!(!jumped(&at(1_000_000, 0), &at(1_000_250, 250)));
        assert!(!jumped(&at(1_000_000, 0), &at(1_000_900, 250)));
        assert!(jumped(&at(1_000_000, 0), &at(1_002_000, 250)));
        assert!(jumped(&at(1_000_000, 0), &at(990_000, 250)));
        assert!(jumped(&Playing::default(), &at(1_000_000, 0)));
        assert!(!jumped(&Playing::default(), &Playing::default()));
    }
}
