//! The HVSC song length database (`Songlengths.md5`), keyed by the MD5 of the
//! whole SID file.

use std::collections::HashMap;

#[derive(Default)]
pub struct SongLengths {
    entries: HashMap<String, Vec<String>>,
}

impl SongLengths {
    pub fn parse(text: &str) -> SongLengths {
        let mut entries = HashMap::new();
        let mut in_database = false;
        for line in text.lines() {
            let line = line.trim();
            if line.starts_with(';') || line.is_empty() {
                continue;
            }
            if let Some(heading) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                in_database = heading.trim().eq_ignore_ascii_case("database");
                continue;
            }
            if !in_database {
                continue;
            }
            if let Some((key, value)) = line.split_once('=') {
                let times = value
                    .split_ascii_whitespace()
                    .map(|t| t.chars().take(9).collect())
                    .collect();
                entries
                    .entry(key.trim().to_ascii_lowercase())
                    .or_insert(times);
            }
        }
        SongLengths { entries }
    }

    /// Length in seconds of `song` (1-based) of the tune with this MD5, `None`
    /// when it is unknown or malformed.
    pub fn length(&self, md5: &str, song: usize) -> Option<u32> {
        let times = self.entries.get(&md5.to_ascii_lowercase())?;
        if song == 0 || times.len() < song {
            return None;
        }
        if times[..song].iter().any(|t| t.matches(':').count() != 1) {
            return None;
        }
        Some(parse_time_stamp(&times[song - 1]))
    }
}

/// Reads `m:s`, ignoring any fraction. Old `0:00` entries count as one second.
fn parse_time_stamp(s: &str) -> u32 {
    let s = s.as_bytes();
    let mut seconds = 0u32;
    let mut got_digits = false;
    let mut p = 0;
    for _ in 0..2 {
        let start = p;
        while p < s.len() && s[p].is_ascii_digit() {
            p += 1;
        }
        if p > start {
            got_digits = true;
            seconds += std::str::from_utf8(&s[start..p])
                .unwrap()
                .parse::<u32>()
                .unwrap_or(0);
        }
        if p < s.len() && s[p] == b':' {
            seconds *= 60;
            p += 1;
        }
    }
    match (got_digits, seconds) {
        (false, _) => 0,
        (true, 0) => 1,
        (true, s) => s,
    }
}

#[cfg(test)]
#[path = "tests/songlengths_tests.rs"]
mod tests;
