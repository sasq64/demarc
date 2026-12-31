use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::bail;
use database::files::{DbFilter, collect_db_text};

use super::*;
use crate::screen::Color;
use crate::{CSDB, art, font};

const DB: &str = "# CSDb database\n# Platform:C64\n\
    id:1\ttitle:Embryo\tauthor:Padua\tdate:2001\tcategory:Demo\tdownload:http://a.b/1.zip\n\
    id:2\ttitle:A Title That Is Much Longer Than The Screen Is Wide\tauthor:Someone\tdate:1999\tcategory:Demo\tdownload:http://a.b/2.zip\n\
    id:3\ttitle:Tune\tauthor:Padua\tcategory:Music\tdownload:http://a.b/3.zip\n";

#[derive(Default)]
struct Seen {
    downloads: Vec<&'static str>,
    started: Vec<&'static str>,
    answers: Vec<Result<String>>,
}

struct Fake(Arc<Mutex<Seen>>, bool);

impl Host for Fake {
    fn can_start(&self) -> bool {
        self.1
    }
    fn start(&mut self, file: &EmuFile) {
        self.0.lock().unwrap().started.push(file.game_info.title);
    }
    fn download(&mut self, file: &EmuFile) {
        self.0.lock().unwrap().downloads.push(file.game_info.title);
    }
    fn poll(&mut self) -> Option<Result<String>> {
        self.0.lock().unwrap().answers.pop()
    }
}

fn load(text: String) -> Result<&'static [EmuFile]> {
    let mut files = Vec::new();
    collect_db_text(text.leak(), &DbFilter::default(), &mut files);
    Ok(files.leak())
}

fn bbs(text: impl Into<String>, can_start: bool) -> (Bbs, Arc<Mutex<Seen>>) {
    let (seen, text) = (Arc::new(Mutex::new(Seen::default())), text.into());
    (Bbs::new(&CSDB, (40, 25), Box::new(Fake(seen.clone(), can_start)), move || load(text)), seen)
}

fn settle(bbs: &mut Bbs) {
    let end = Instant::now() + Duration::from_secs(20);
    while bbs.is_busy() {
        assert!(Instant::now() < end, "still busy:\n{}", bbs.screen().text());
        std::thread::sleep(Duration::from_millis(1));
        bbs.tick();
    }
}

fn press(bbs: &mut Bbs, keys: &[Key]) {
    for key in keys {
        bbs.key(*key);
        settle(bbs);
    }
}

fn type_text(bbs: &mut Bbs, text: &str) {
    text.chars().for_each(|c| bbs.key(Key::Char(c)));
}

/// The text of the bar.
fn bar(bbs: &Bbs) -> String {
    let screen = bbs.screen();
    let bars: Vec<_> = (0..screen.rows()).filter(|row| screen.row(*row)[0].paper == Color::White).collect();
    assert_eq!(bars.len(), 1, "{}", screen.text());
    let text: String = screen.row(bars[0]).iter().map(|cell| cell.c).collect();
    text.trim().to_owned()
}

/// Open the menu row `name`.
fn enter(bbs: &mut Bbs, name: &str) {
    press(bbs, &[Key::Home]);
    while bar(bbs) != name {
        let was = bar(bbs);
        press(bbs, &[Key::Down]);
        assert_ne!(bar(bbs), was, "no {name}");
    }
    press(bbs, &[Key::Enter]);
}

#[test]
fn the_logo_fits() {
    let (width, height) = art::size(CSDB.logo);
    assert!(width <= 40 && height <= 18, "{width}x{height}");
    let text = CSDB.logo.split("%").next().unwrap();
    assert!(text.lines().flat_map(str::chars).all(font::has));
}

#[test]
fn from_logon_to_an_entry_and_back() {
    let (mut bbs, _) = bbs(DB, false);
    assert!(bbs.screen().text().contains("LOGON:"));
    type_text(&mut bbs, "me");
    assert!(bbs.screen().text().contains("LOGON: me"));
    press(&mut bbs, &[Key::Enter]);
    let menu = bbs.screen().text();
    for row in ["All", "Parties", "Categories", "Authors", "New Releases"] {
        assert!(menu.contains(row), "{menu}");
    }
    assert!(!menu.contains("System"));
    enter(&mut bbs, "Categories");
    enter(&mut bbs, "Demo");
    assert_eq!(bar(&bbs), "Embryo / Padua                    2001");
    press(&mut bbs, &[Key::Enter]);
    let popup = bbs.screen().text();
    assert!(popup.contains("DOWNLOAD") && popup.contains("START"), "{popup}");
    press(&mut bbs, &[Key::Escape, Key::Escape]);
    assert_eq!(bar(&bbs), "Demo");
    press(&mut bbs, &[Key::Escape]);
    assert_eq!(bar(&bbs), "Categories");
    press(&mut bbs, &[Key::Escape]);
    assert!(bbs.screen().text().contains("LOGON:"));
    press(&mut bbs, &[Key::Enter]);
    assert_eq!(bar(&bbs), "Categories");
}

#[test]
fn a_long_title_is_cut_in_the_list_and_whole_in_the_popup() {
    let (mut bbs, _) = bbs(DB, false);
    press(&mut bbs, &[Key::Enter]);
    enter(&mut bbs, "All");
    press(&mut bbs, &[Key::Down]);
    assert_eq!(bar(&bbs), "A Title That Is Much Longer Than… 1999");
    press(&mut bbs, &[Key::Enter]);
    let popup = bbs.screen().text();
    assert!(popup.contains("A Title That Is Much Longer Than") && popup.contains("The Screen Is Wide"), "{popup}");
}

#[test]
fn typing_filters_and_escape_clears_that_first() {
    let (mut bbs, _) = bbs(DB, false);
    press(&mut bbs, &[Key::Enter]);
    enter(&mut bbs, "All");
    type_text(&mut bbs, "tune");
    assert_eq!(bar(&bbs), "Tune / Padua");
    assert!(!bbs.screen().text().contains("Embryo"));
    type_text(&mut bbs, "x");
    press(&mut bbs, &[Key::Enter, Key::Down, Key::PageDown, Key::End]);
    press(&mut bbs, &[Key::Backspace]);
    assert_eq!(bar(&bbs), "Tune / Padua");
    press(&mut bbs, &[Key::Escape]);
    assert!(bar(&bbs).starts_with("Embryo"));
    press(&mut bbs, &[Key::Escape]);
    assert_eq!(bar(&bbs), "All");
}

#[test]
fn a_long_list_scrolls_and_is_as_it_was_left() {
    let mut text = "# CSDb\n".to_owned();
    for i in 0..100 {
        text += &format!("id:{i}\ttitle:Demo {i:03}\tcategory:Demo\tparty:Party {i:03};Demo;1\tdownload:http://a.b/{i}.zip\n");
    }
    let (mut bbs, _) = bbs(text, false);
    press(&mut bbs, &[Key::Enter]);
    enter(&mut bbs, "All");
    press(&mut bbs, &[Key::PageDown, Key::PageDown]);
    assert_eq!(bar(&bbs), "Demo 042");
    press(&mut bbs, &[Key::End, Key::Down]);
    assert_eq!(bar(&bbs), "Demo 099");
    assert_eq!(bbs.screen().text().matches("Demo 0").count(), 21);
    press(&mut bbs, &[Key::Home, Key::Up]);
    assert_eq!(bar(&bbs), "Demo 000");
    press(&mut bbs, &[Key::Escape]);
    enter(&mut bbs, "Parties");
    press(&mut bbs, &[Key::PageDown, Key::PageDown, Key::PageDown, Key::Up]);
    let left = bbs.screen().clone();
    press(&mut bbs, &[Key::Enter]);
    assert_ne!(*bbs.screen(), left);
    press(&mut bbs, &[Key::Escape]);
    assert_eq!(bbs.screen().text(), left.text());
}

#[test]
fn downloads_and_says_how_it_went() {
    let (mut bbs, seen) = bbs(DB, false);
    press(&mut bbs, &[Key::Enter]);
    enter(&mut bbs, "All");
    press(&mut bbs, &[Key::Enter]);
    // START is not there to be chosen.
    press(&mut bbs, &[Key::Right]);
    bbs.key(Key::Enter);
    assert!(bbs.is_busy() && bbs.screen().text().contains("DOWNLOADING"));
    bbs.key(Key::Escape);
    bbs.key(Key::Enter);
    assert!(bbs.is_busy());
    seen.lock().unwrap().answers.push(Ok("On the desk: Embryo".into()));
    settle(&mut bbs);
    assert!(bbs.screen().text().contains("On the desk: Embryo"));
    press(&mut bbs, &[Key::Enter]);
    assert_eq!(bar(&bbs), "Embryo / Padua                    2001");
    seen.lock().unwrap().answers.push(Err(anyhow::anyhow!("No such file")));
    press(&mut bbs, &[Key::Enter, Key::Enter]);
    assert!(bbs.screen().text().contains("No such file"));
    let seen = seen.lock().unwrap();
    assert_eq!(seen.downloads, ["Embryo", "Embryo"]);
    assert!(seen.started.is_empty());
}

#[test]
fn starts_where_that_can_be_done() {
    let (mut bbs, seen) = bbs(DB, true);
    press(&mut bbs, &[Key::Enter]);
    enter(&mut bbs, "All");
    press(&mut bbs, &[Key::Enter, Key::Right, Key::Enter]);
    assert_eq!(seen.lock().unwrap().started, ["Embryo"]);
}

#[test]
fn says_that_there_is_no_database() {
    let host = Box::new(Fake(Arc::default(), false));
    let mut bbs = Bbs::new(&CSDB, (40, 25), host, || bail!("gone"));
    press(&mut bbs, &[Key::Enter]);
    assert!(bbs.screen().text().contains("could not be read"));
    press(&mut bbs, &[Key::Enter]);
    assert!(bbs.screen().text().contains("LOGON:") && !bbs.screen().text().contains("could not"));
}

#[test]
fn a_file_is_sorted_by_rank() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("csdb.txt");
    // A rating, from 0 to 10.
    std::fs::write(&path, "# CSDb\n\
        id:1\ttitle:None\tauthor:A\tcategory:Demo\tdownload:http://a.b/1.zip\n\
        id:2\ttitle:Good\tauthor:B\tcategory:Demo\trating:7.5\tdownload:http://a.b/2.zip\n\
        id:3\ttitle:Best\tauthor:C\tcategory:Demo\trating:9.5\tdownload:http://a.b/3.zip\n").unwrap();
    let files = crate::load_db(&path).unwrap();
    let titles: Vec<_> = files.iter().map(|file| file.game_info.title).collect();
    assert_eq!(titles, ["Best", "Good", "None"]);
}
