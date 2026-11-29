use std::{
    fs,
    io::{self, IsTerminal, Read},
    path::Path,
};

use anyhow::{Context, Result};
use regex::Regex;
use tracing::{info, warn};

use crate::{
    emu_file::{
        CompactDate, DbHeader, EmuFile, FileSource, GameInfo, Meta, UrlList, add_derived, boxed,
        is_plain, set_pair, split_values,
    },
    m3u::M3u,
    utils::{is_disk_image, unpack_if_packed},
};

fn handle_m3u(in_path: &Path) -> Result<EmuFile> {
    let mut title: &'static str = "";
    let mut group: &'static str = "";
    let mut date = CompactDate::default();
    let mut meta = Vec::new();
    let mut platforms = Box::default();
    let mut categories = Box::default();

    let m3u = M3u::from_file(in_path)?;

    let path = (if m3u.files.is_empty() {
        in_path.parent().unwrap()
    } else {
        in_path
    })
    .to_owned();

    info!("{:?}", m3u.tags);
    for (key, val) in m3u.tags {
        if key == "title" {
            title = leak(val);
        } else if key == "group" {
            group = leak(val);
        } else if key == "year" {
            let year = val.parse::<u32>().unwrap_or(0);
            date = CompactDate::new(year, 0, 0)?;
        } else if key == "platform" {
            platforms = split_values(leak(val));
        } else if key == "category" {
            categories = split_values(leak(val));
        } else {
            set_pair(&mut meta, leak(key), leak(val));
        }
    }
    Ok(EmuFile {
        path: path.into(),
        meta: meta.into(),
        game_info: GameInfo {
            title,
            group,
            date,
            category: "???",
            ..Default::default()
        },
        platforms,
        categories,
    })
}

// Lives beside `Override`, whose fields are what wants the `'static`.
pub use release_io::leak;

/// Parse a tab-separated demo database file into `EmuFile` entries appended to
/// `out`.
///
/// Each non-blank line holds `key:value` fields separated by tabs, in any order
/// (`id:1\ttitle:Zentro 4\tauthor:Zenith\t…`). Every field becomes meta on the
/// entry; `title`, `author` and the year — the first `-`/`/`/`.`-delimited part
/// of `date` — additionally fill in its [`GameInfo`]. A field with nothing
/// after its colon is ignored, so a db may either write it empty or leave it
/// out. The `download` field becomes the entry's path and is fetched on demand
/// the first time it's loaded (see [`FileSource::resolve`]). Lines with no URL
/// are skipped.
///
/// A `# Platform:<name>` header line applies to every line below it, becoming a
/// `platform` meta on each entry that doesn't name one itself. A header line
/// may carry further `key:value` pairs (`# Platform:Amiga amiberry_model:A500`), which
/// likewise become meta on every entry below it — see [`parse_db_header`].
///
/// `# PLATFORMS A:Amiga,B:Windows` and `# CATEGORIES A:Demo,…` headers let a
/// line write `pAB` for `platform:Amiga;Windows`, one code per value.
///
/// A db packed with gzip, bzip2 or Unix compress (`csdb.txt.gz`) is unpacked
/// first, so it can be loaded exactly like the plain text file.
///
/// `filter` narrows down which lines are collected — see [`DbFilter`].
///
/// Returns the name the db goes by — see [`db_name`].
pub fn collect_db(path: &Path, filter: &DbFilter, out: &mut Vec<EmuFile>) -> Result<String> {
    Ok(collect_db_unless(path, filter, out, |_| false)?.expect("never skipped"))
}

/// [`collect_db`], but nothing is collected and `None` returned when `skip`
/// is true for the db's name.
pub fn collect_db_unless(
    path: &Path,
    filter: &DbFilter,
    out: &mut Vec<EmuFile>,
    skip: impl Fn(&str) -> bool,
) -> Result<Option<String>> {
    let data =
        fs::read(path).with_context(|| format!("Failed to read db file {}", path.display()))?;
    let text = db_text(data, &format!("db file {}", path.display()))?;
    let fallback = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "db".into());
    #[cfg(feature = "desktop")]
    let modland = crate::modland::is_index(text);
    #[cfg(not(feature = "desktop"))]
    let modland = false;
    let name = if modland {
        "Modland".into()
    } else {
        db_name(text, fallback)
    };
    if skip(&name) {
        return Ok(None);
    }
    #[cfg(feature = "desktop")]
    if modland {
        let start = out.len();
        crate::modland::collect(text, filter, out);
        tag_db(&mut out[start..], &name);
    }
    if !modland {
        collect_entries(text, filter, Some(&name), out);
    }
    Ok(Some(name))
}

/// Record which db the entries came from, since ids are only unique within one.
#[cfg(feature = "desktop")]
fn tag_db(files: &mut [EmuFile], name: &str) {
    let name = leak(name.to_string());
    for file in files {
        file.meta.insert_if_absent("db", name);
    }
}

/// What to call a db: the first word of its first comment line, so
/// `# Demozoo release database (https://demozoo.org/)` is `Demozoo`.
///
/// Falls back to `fallback` (the file name) when there is no comment, or when
/// the first one is a `key:value` header rather than prose — see
/// [`parse_db_header`].
fn db_name(text: &str, fallback: String) -> String {
    let first = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .find_map(|l| l.strip_prefix('#'))
        .and_then(|c| c.split_whitespace().next());
    match first {
        Some(word) if !word.contains(':') => word.into(),
        _ => fallback,
    }
}

/// Turn the raw bytes of a db into its text, unpacking it first when it is a
/// packed file (see [`unpack_if_packed`]). `what` names the source for errors.
///
/// The text is leaked, because the entries [`collect_db_text`] builds from it
/// borrow their fields straight out of it and are kept for the whole run — see
/// [`leak`]. This is the one big leak: a db is read once, and slicing it beats
/// copying every field of every line into its own `String`.
fn db_text(data: Vec<u8>, what: &str) -> Result<&'static str> {
    let data = unpack_if_packed(data).with_context(|| format!("Failed to unpack {what}"))?;
    let text = String::from_utf8(data).with_context(|| format!("Failed to read {what}"))?;
    Ok(leak(text))
}

/// Which db lines to keep, as regexes matched against the raw fields of a line
/// before it is parsed, so a pattern can pick on any field (`category:Demo`,
/// `author:Fairlight`).
///
/// A line has to match *every* `include` pattern and must not match *any*
/// `exclude` pattern, so repeating `-I` narrows the selection down while
/// repeating `-X` widens what is thrown away. Header comments are always read,
/// so the platform and meta they set still apply to the lines that survive.
#[derive(Default)]
pub struct DbFilter<'a> {
    pub include: &'a [Regex],
    pub exclude: &'a [Regex],
}

impl DbFilter<'_> {
    pub(crate) fn keeps(&self, line: &str) -> bool {
        self.keeps_by(|re| matches_field(re, line))
    }

    fn keeps_by(&self, matches: impl Fn(&Regex) -> bool) -> bool {
        self.include.iter().all(&matches) && !self.exclude.iter().any(&matches)
    }

    fn is_empty(&self) -> bool {
        self.include.is_empty() && self.exclude.is_empty()
    }
}

/// Whether `re` matches any one of the line's tab-separated fields.
///
/// Matching field by field rather than the whole line keeps a pattern inside
/// the field it names: `author:.*Firefox` can't run past the end of `author:`
/// and pick up a `Firefox` somewhere later on the line. It also lets `^` and
/// `$` anchor to a field, so `^category:Demo$` picks plain demos while leaving
/// `category:Demoshow` alone. The flip side is that a pattern can no longer
/// span two fields at once.
fn matches_field(re: &Regex, line: &str) -> bool {
    line.split('\t').any(|field| re.is_match(field))
}

/// Load a db piped in on stdin, so entries can be filtered before they reach
/// demarc (`grep Amiga bitworld.txt | demarc`). Anything on stdin is taken to
/// be a db in the format [`collect_db`] describes, packed (`demarc < csdb.txt.gz`)
/// or not.
///
/// Does nothing when stdin is a terminal — there's nothing piped in then, and
/// reading would just block waiting for the user to type a db.
pub fn collect_db_stdin(filter: &DbFilter, out: &mut Vec<EmuFile>) -> Result<Option<String>> {
    if io::stdin().is_terminal() {
        return Ok(None);
    }
    let mut data = Vec::new();
    io::stdin()
        .read_to_end(&mut data)
        .context("Failed to read db from stdin")?;
    let text = db_text(data, "db from stdin")?;
    let name = db_name(text, "stdin".into());
    collect_entries(text, filter, Some(&name), out);
    Ok(Some(name))
}

/// Read a header comment such as `# Platform:Amiga amiberry_model:A500`, which
/// applies to every line below it: `Platform` names the platform the entries
/// are for, and every other pair becomes meta merged into each entry (a
/// db can this way set emulator settings for all its lines at once).
///
/// Only a comment made up entirely of `key:value` pairs is a header, so an
/// ordinary prose comment never turns into meta.
fn parse_db_header(
    comment: &'static str,
    platform: &mut Option<&'static str>,
    meta: &mut Vec<(&'static str, &'static str)>,
) {
    let Some(fields) = comment
        .split_whitespace()
        .map(|field| field.split_once(':'))
        .collect::<Option<Vec<_>>>()
    else {
        return;
    };
    if fields.is_empty() || fields.iter().any(|(k, v)| k.is_empty() || v.is_empty()) {
        return;
    }
    for (key, val) in fields {
        if key.eq_ignore_ascii_case("platform") {
            *platform = Some(val);
        } else {
            set_pair(meta, key, val);
        }
    }
}

/// Code characters of the `# PLATFORMS` / `# CATEGORIES` tables, in order.
fn code_index(c: u8) -> Option<usize> {
    match c {
        b'A'..=b'Z' => Some((c - b'A') as usize),
        b'a'..=b'z' => Some((c - b'a') as usize + 26),
        b'0'..=b'9' => Some((c - b'0') as usize + 52),
        _ => None,
    }
}

/// Parse `A:Amiga,B:Windows` into a table indexed by [`code_index`].
fn parse_code_table(list: &'static str) -> Vec<&'static str> {
    let mut table = Vec::new();
    for (code, name) in list.split(',').filter_map(|e| e.split_once(':')) {
        let Some(i) = code.bytes().next().and_then(code_index) else {
            continue;
        };
        if table.len() <= i {
            table.resize(i + 1, "");
        }
        table[i] = name;
    }
    table
}

fn decode(table: &[&'static str], codes: &str) -> Box<[&'static str]> {
    boxed(codes.bytes().filter_map(|c| {
        let name = code_index(c)
            .and_then(|i| table.get(i))
            .filter(|n| !n.is_empty());
        if name.is_none() {
            warn!("Unknown db code {:?}", c as char);
        }
        name.copied()
    }))
}

/// Parse the contents of a db file — see [`collect_db`] for the format.
pub fn collect_db_text(text: &'static str, filter: &DbFilter, out: &mut Vec<EmuFile>) {
    collect_entries(text, filter, None, out);
}

/// `db`, if given, is recorded on every entry: ids are only unique within one.
fn collect_entries(
    text: &'static str,
    filter: &DbFilter,
    db: Option<&str>,
    out: &mut Vec<EmuFile>,
) {
    let db = db.map(|name| leak(name.to_string()));
    let mut file_platform: Option<&'static str> = None;

    // Meta from header comments, applied to every entry below them.
    let mut file_meta = Vec::<(&'static str, &'static str)>::new();

    let mut platform_table = Vec::new();
    let mut category_table = Vec::new();

    let make_header = |meta: &Vec<_>| -> &'static DbHeader {
        let meta = meta.clone();
        Box::leak(Box::new(DbHeader { meta, db }))
    };
    let mut header = make_header(&file_meta);

    // Reused for every line.
    let mut fields = Vec::new();

    for l in text.lines() {
        let line = l.trim();

        if line.is_empty() {
            continue;
        }
        if let Some(comment) = line.strip_prefix('#') {
            let comment = comment.trim_start();
            if let Some(list) = comment.strip_prefix("PLATFORMS ") {
                platform_table = parse_code_table(list);
            } else if let Some(list) = comment.strip_prefix("CATEGORIES ") {
                category_table = parse_code_table(list);
            } else {
                parse_db_header(comment, &mut file_platform, &mut file_meta);
                if header.meta != file_meta {
                    header = make_header(&file_meta);
                }
            }
            continue;
        }
        let coded = !platform_table.is_empty() || !category_table.is_empty();
        if !coded && !filter.keeps(line) {
            continue;
        }

        fields.clear();
        // A `platform` field on the line itself is set below and wins.
        let mut platforms = file_platform.map(split_values).unwrap_or_default();
        let mut categories = Box::default();
        let mut urls = UrlList::default();
        for field in line.split('\t') {
            let Some((key, val)) = field.split_once(':') else {
                match field.split_at_checked(1) {
                    Some(("p", codes)) => platforms = decode(&platform_table, codes),
                    Some(("c", codes)) => categories = decode(&category_table, codes),
                    _ => {}
                }
                continue;
            };
            // An empty field says nothing, so it means the same as one that
            // isn't there — and doesn't override the header meta.
            if val.trim().is_empty() {
                continue;
            }
            match key {
                "platform" => platforms = split_values(val),
                "category" => categories = split_values(val),
                _ => {
                    if key == "download" {
                        urls = UrlList::parse_field(val);
                    }
                    fields.push((key, val));
                }
            }
        }
        if urls.is_empty() {
            continue;
        }
        if coded && !filter.is_empty() {
            let lists = [("platform", &platforms), ("category", &categories)]
                .into_iter()
                .filter(|(_, v)| !v.is_empty())
                .map(|(k, v)| format!("{k}:{}", v.join(";")))
                .collect::<Vec<_>>();
            let keep = filter.keeps_by(|re| {
                line.split('\t')
                    .filter(|f| f.contains(':'))
                    .chain(lists.iter().map(String::as_str))
                    .any(|f| re.is_match(f))
            });
            if !keep {
                continue;
            }
        }

        let (meta, game_info) = if is_plain(&fields) {
            let field = |key: &str| fields.iter().chain(&header.meta).find(|f| f.0 == key);
            (
                Meta::from_line(line, header),
                GameInfo::from_fields(|key| field(key).map(|f| f.1), &categories),
            )
        } else {
            let mut pairs = header.meta.clone();
            for &(key, val) in &fields {
                set_pair(&mut pairs, key, val);
            }
            add_derived(&mut pairs, db);
            let meta = Meta::from(pairs);
            let game_info = GameInfo::new(&meta, &categories);
            (meta, game_info)
        };

        out.push(EmuFile {
            game_info,
            path: FileSource::Url(urls),
            meta,
            platforms,
            categories,
        });
    }
}

pub fn collect_file(in_path: &Path) -> Result<EmuFile> {
    if in_path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("m3u"))
    {
        handle_m3u(in_path)
    } else {
        let title = leak(
            in_path
                .file_stem()
                .context("No file stem")?
                .to_string_lossy()
                .into_owned(),
        );
        let path = match in_path.to_str() {
            Some(url) if url.starts_with("http://") || url.starts_with("https://") => {
                FileSource::Url(UrlList::parse_field(leak(url.to_owned())))
            }
            _ => in_path.into(),
        };
        Ok(EmuFile {
            path,
            game_info: GameInfo {
                title,
                ..Default::default()
            },
            ..Default::default()
        })
    }
}

/// Recursively collect all detected emulator files under `dir` into `out`.
/// Does not unpack archives, but collects metadata from m3u files
/// Rule-of-thumb: Collect only cheap information, since there can be a lot of files
fn collect_files_(dir: &Path, out: &mut Vec<EmuFile>, many: bool) -> Result<()> {
    let entries = std::fs::read_dir(dir)
        .with_context(|| format!("Failed to read directory {}", dir.display()))?;
    let mut files = vec![];
    let mut dirs = vec![];
    let mut disk_images = true;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            dirs.push(path);
        } else if path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("m3u"))
        {
            // We found an m3u, don't recurse further
            out.push(handle_m3u(&path)?);
            return Ok(());
        } else {
            // NOTE: Images on disk are assumed to be screenshots
            if !is_disk_image(&path) {
                disk_images = false;
            }
            files.push(path);
        }
    }

    // Mixed types in directory, add every valid file one by one. A directory
    // holding nothing but disk images is left to the loader, which mounts the
    // whole set rather than each image on its own.
    if many || !disk_images {
        for f in files {
            out.push(collect_file(&f)?);
        }
    }
    for dir in dirs {
        collect_files_(&dir, out, many)?;
    }
    Ok(())
}

pub fn collect_files(dir: &Path, out: &mut Vec<EmuFile>, many: bool) -> Result<()> {
    let len = out.len();
    collect_files_(dir, out, many).and_then(|_| {
        if len == out.len() {
            out.push(collect_file(dir)?);
        };
        Ok(())
    })
}

#[cfg(test)]
#[path = "tests/files_tests.rs"]
mod tests;
