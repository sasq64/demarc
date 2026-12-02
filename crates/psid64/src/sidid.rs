//! Identifies the music player routine from the byte patterns in a
//! `sidid.cfg` file.

const WILDCARD_ONE: u16 = 0x100;
const WILDCARD_MULTIPLE: u16 = 0x101;
const END: u16 = 0x102;

struct Player {
    name: String,
    patterns: Vec<Vec<u16>>,
}

#[derive(Default)]
pub struct SidId {
    players: Vec<Player>,
}

impl SidId {
    /// Parses a `sidid.cfg`. Returns `None` if a pattern comes before the
    /// first player name.
    pub fn parse(config: &str) -> Option<SidId> {
        let mut players: Vec<Player> = Vec::new();
        for line in config.lines() {
            let mut pattern = Vec::new();
            for token in line.split_ascii_whitespace() {
                match token {
                    "??" => pattern.push(WILDCARD_ONE),
                    "AND" => pattern.push(WILDCARD_MULTIPLE),
                    "END" => {
                        pattern.push(END);
                        players
                            .last_mut()?
                            .patterns
                            .push(std::mem::take(&mut pattern));
                    }
                    t if t.len() == 2 && t.bytes().all(|b| b.is_ascii_hexdigit()) => {
                        pattern.push(u16::from_str_radix(t, 16).unwrap());
                    }
                    name => players.push(Player {
                        name: name.to_string(),
                        patterns: Vec::new(),
                    }),
                }
            }
        }
        Some(SidId { players })
    }

    /// Returns the name of the first player that matches `buffer`.
    pub fn identify(&self, buffer: &[u8]) -> Option<&str> {
        self.players
            .iter()
            .find(|p| p.patterns.iter().any(|pat| matches(pat, buffer)))
            .map(|p| p.name.as_str())
    }
}

fn matches(values: &[u16], buffer: &[u8]) -> bool {
    let mut i = 0;
    let mut j = 0;
    loop {
        while i < buffer.len() && buffer[i] as u16 != values[j] {
            i += 1;
        }
        if i == buffer.len() {
            break;
        }
        let (saved_i, saved_j) = (i, j);
        while i < buffer.len() && (buffer[i] as u16 == values[j] || values[j] == WILDCARD_ONE) {
            i += 1;
            j += 1;
        }
        match values[j] {
            END => break,
            WILDCARD_MULTIPLE => j += 1,
            _ => {
                i = saved_i + 1;
                j = saved_j;
            }
        }
    }
    values[j] == END
}

#[cfg(test)]
#[path = "tests/sidid_tests.rs"]
mod tests;
