//! Lookups in the HVSC `STIL.txt` and `BUGlist.txt`.

use std::collections::HashMap;
use std::path::Path;

#[derive(Default)]
pub struct Stil {
    stil: HashMap<Vec<u8>, Vec<u8>>,
    bugs: HashMap<Vec<u8>, Vec<u8>>,
}

impl Stil {
    /// Reads `DOCUMENTS/STIL.txt` and, if present, `DOCUMENTS/BUGlist.txt`
    /// under the HVSC root.
    pub fn load(hvsc_root: &Path) -> std::io::Result<Stil> {
        let docs = hvsc_root.join("DOCUMENTS");
        let stil = std::fs::read(docs.join("STIL.txt"))?;
        let bugs = std::fs::read(docs.join("BUGlist.txt")).ok();
        Ok(Stil::parse(&stil, bugs.as_deref()))
    }

    pub fn parse(stil: &[u8], bugs: Option<&[u8]>) -> Stil {
        Stil {
            stil: parse_entries(stil),
            bugs: bugs.map(parse_entries).unwrap_or_default(),
        }
    }

    /// The STIL entry for an HVSC path like `/MUSICIANS/H/Hubbard_Rob/Commando.sid`.
    pub fn entry(&self, path: &str) -> Option<&[u8]> {
        lookup(&self.stil, path.as_bytes())
    }

    pub fn bug(&self, path: &str) -> Option<&[u8]> {
        lookup(&self.bugs, path.as_bytes())
    }

    /// The comment for the directory that `path` is in.
    pub fn global_comment(&self, path: &str) -> Option<&[u8]> {
        let dir = &path[..=path.rfind('/')?];
        lookup(&self.stil, dir.as_bytes())
    }
}

fn lookup<'a>(map: &'a HashMap<Vec<u8>, Vec<u8>>, path: &[u8]) -> Option<&'a [u8]> {
    map.get(&path.to_ascii_lowercase())
        .map(Vec::as_slice)
        .filter(|e| !e.is_empty())
}

/// Maps each line starting with `/` to the lines that follow it, up to the
/// next empty line.
fn parse_entries(text: &[u8]) -> HashMap<Vec<u8>, Vec<u8>> {
    let mut entries = HashMap::new();
    let mut current: Option<(Vec<u8>, Vec<u8>)> = None;
    for line in text.split(|&c| c == b'\n') {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        if let Some((_, body)) = current.as_mut() {
            if line.is_empty() {
                let (key, body) = current.take().unwrap();
                entries.entry(key).or_insert(body);
            } else {
                body.extend_from_slice(line);
                body.push(b'\n');
            }
        } else if line.first() == Some(&b'/') {
            current = Some((line.to_ascii_lowercase(), Vec::new()));
        }
    }
    if let Some((key, body)) = current {
        entries.entry(key).or_insert(body);
    }
    entries
}

#[cfg(test)]
#[path = "tests/stil_tests.rs"]
mod tests;
