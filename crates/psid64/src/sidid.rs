//! Identifies the music player routine from the byte patterns in a
//! `sidid.cfg` file.

#[derive(Clone, Copy, PartialEq, Eq)]
enum Token {
    Byte(u8),
    /// `??`: any one byte.
    Any,
    /// `AND`: the rest of the pattern may follow anywhere later.
    Gap,
    End,
}

impl Token {
    fn accepts(self, byte: u8) -> bool {
        self == Token::Any || self == Token::Byte(byte)
    }
}

struct Player {
    name: String,
    patterns: Vec<Vec<Token>>,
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
                    "??" => pattern.push(Token::Any),
                    "AND" => pattern.push(Token::Gap),
                    "END" => {
                        pattern.push(Token::End);
                        players
                            .last_mut()?
                            .patterns
                            .push(std::mem::take(&mut pattern));
                    }
                    t if t.len() == 2 && t.bytes().all(|b| b.is_ascii_hexdigit()) => {
                        pattern.push(Token::Byte(u8::from_str_radix(t, 16).unwrap()));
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

fn matches(pattern: &[Token], buffer: &[u8]) -> bool {
    let mut i = 0;
    let mut j = 0;
    loop {
        while i < buffer.len() && pattern[j] != Token::Byte(buffer[i]) {
            i += 1;
        }
        if i == buffer.len() {
            break;
        }
        let (saved_i, saved_j) = (i, j);
        while i < buffer.len() && pattern[j].accepts(buffer[i]) {
            i += 1;
            j += 1;
        }
        match pattern[j] {
            Token::End => break,
            Token::Gap => j += 1,
            _ => {
                i = saved_i + 1;
                j = saved_j;
            }
        }
    }
    pattern[j] == Token::End
}

#[cfg(test)]
#[path = "tests/sidid_tests.rs"]
mod tests;
