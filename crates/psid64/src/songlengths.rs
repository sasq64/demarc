//! The HVSC song length database (`Songlengths.md5`), keyed by the MD5 of the
//! whole SID file.

use std::collections::HashMap;

#[derive(Default)]
pub struct SongLengths {
    /// Each song's length, `None` where the entry is malformed.
    entries: HashMap<String, Vec<Option<u32>>>,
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
                let times = value.split_ascii_whitespace().map(parse_entry).collect();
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
        let times = self.entries.get(&md5.to_ascii_lowercase())?.get(..song)?;
        // A malformed entry spoils the songs after it too.
        if times.contains(&None) {
            return None;
        }
        times.last().copied().flatten()
    }
}

/// One time from the database, cut to the 9 characters the original reads.
fn parse_entry(time: &str) -> Option<u32> {
    let time: String = time.chars().take(9).collect();
    (time.matches(':').count() == 1).then(|| parse_time_stamp(&time))
}

/// Reads `m:s`, ignoring any fraction. Old `0:00` entries count as one second.
fn parse_time_stamp(s: &str) -> u32 {
    let number = |t: &str| {
        let len = t.bytes().take_while(u8::is_ascii_digit).count();
        (len > 0).then(|| t[..len].parse::<u64>().unwrap_or(u64::MAX))
    };
    let (minutes, seconds) = match s.split_once(':') {
        Some((m, rest)) if m.bytes().all(|b| b.is_ascii_digit()) => (number(m), number(rest)),
        _ => (None, number(s)),
    };
    if minutes.is_none() && seconds.is_none() {
        return 0;
    }
    let total = minutes
        .unwrap_or(0)
        .saturating_mul(60)
        .saturating_add(seconds.unwrap_or(0));
    u32::try_from(total).unwrap_or(u32::MAX).max(1)
}

#[cfg(test)]
#[path = "tests/songlengths_tests.rs"]
mod tests;
