use super::*;
use std::cell::RefCell;

/// Run `fetch_first_available` over `urls`, failing every URL whose path
/// isn't `works`, and report which URLs were tried alongside the result.
fn walk(urls: &[&str], works: &str) -> (Vec<String>, Result<PathBuf>) {
    let tried = RefCell::new(Vec::new());
    let result = fetch_first_available(urls, &mut |url: &str| {
        tried.borrow_mut().push(url.to_string());
        if url.ends_with(works) {
            Ok(PathBuf::from(works))
        } else {
            Err(anyhow!("{url} is dead"))
        }
    });
    (tried.into_inner(), result)
}

/// Run `fetch_release` over the downloads of a release, with `dead` naming
/// the URLs that fail; a URL that works downloads a file named after its
/// last path segment. Reports the URLs tried alongside the result.
fn load(urls: &[&str], dead: &[&str]) -> (Vec<String>, Result<PathBuf>) {
    let cache = tempfile::tempdir().expect("temp dir");
    let tried = RefCell::new(Vec::new());
    let result = fetch_release(&release_downloads(urls), |url: &str, _| {
        tried.borrow_mut().push(url.to_string());
        if dead.iter().any(|d| url.ends_with(d)) {
            return Err(anyhow!("{url} is dead"));
        }
        let path = cache.path().join(url_file_name(url).expect("a file name"));
        std::fs::write(&path, url.as_bytes())?;
        Ok(path)
    })
    .map(|(path, _)| path);
    (tried.into_inner(), result)
}

/// The names of the files in `dir`, sorted.
fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .expect("a directory")
        .map(|e| {
            e.expect("an entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    names.sort();
    names
}

/// A dead first link only rules out that URL: the next one is tried, and
/// nothing past the one that works is touched.
#[test]
fn a_failed_download_falls_back_to_the_next_url() {
    let (tried, result) = walk(
        &[
            "https://dead.example/demo.zip",
            "https://mirror.example/demo.lha",
            "https://never.example/demo.lzx",
        ],
        "demo.lha",
    );
    assert_eq!(result.unwrap(), PathBuf::from("demo.lha"));
    assert_eq!(
        tried,
        vec![
            "https://dead.example/demo.zip",
            "https://mirror.example/demo.lha"
        ]
    );
}

/// With every URL dead the walk reports the last failure, so the message
/// the user sees comes from the attempt that ran out of alternatives.
#[test]
fn all_urls_failing_reports_the_last_failure() {
    let (tried, result) = walk(
        &["https://a.example/demo.zip", "https://b.example/demo.zip"],
        "nothing.zip",
    );
    assert_eq!(tried.len(), 2);
    assert_eq!(
        result.unwrap_err().to_string(),
        "https://b.example/demo.zip is dead"
    );
}

/// A disk set that can't be had at all falls through to the release's
/// other downloads: D.O.S. by Andromeda is listed as one disk in two
/// formats plus a `.zip`, and with amigascne down the `.zip` still loads.
#[test]
fn a_dead_disk_set_falls_back_to_the_next_download() {
    let (tried, result) = load(
        &[
            "AmigascneFile:/Groups/A/Andromeda/Andromeda-dos.adf",
            "AmigascneFile:/Groups/A/Andromeda/ANDROMEDA-DOS.dms",
            "SceneOrgFile:/parties/1992/thegathering92/amiga_demo/andromeda-d_o_s.zip",
        ],
        &["Andromeda-dos.adf", "ANDROMEDA-DOS.dms"],
    );
    assert_eq!(tried.len(), 3, "every download tried: {tried:?}");
    assert_eq!(result.unwrap().file_name().unwrap(), "andromeda-d_o_s.zip");
}

/// One disk in two formats is one disk: the second format is tried when the
/// first is dead, and the set is complete with just the one that worked.
#[test]
fn a_dead_disk_falls_back_to_its_other_format() {
    let (tried, result) = load(
        &[
            "https://a.example/Andromeda-dos.adf",
            "https://b.example/ANDROMEDA-DOS.dms",
        ],
        &["Andromeda-dos.adf"],
    );
    assert_eq!(tried.len(), 2);
    assert_eq!(names(&result.unwrap()), vec!["ANDROMEDA-DOS.dms"]);
}

/// Differently named images are the disks of one set, so all of them are
/// fetched — into one directory, whatever format each disk is in.
#[test]
fn a_disk_set_fetches_every_disk() {
    let (_, result) = load(
        &[
            "https://a.example/hardwired-1.dms",
            "https://a.example/hardwired-2.adf",
        ],
        &[],
    );
    assert_eq!(
        names(&result.unwrap()),
        vec!["hardwired-1.dms", "hardwired-2.adf"]
    );
}

/// A disk with no working copy anywhere fails the whole set rather than
/// booting half of it — and then the release's other downloads get a go.
#[test]
fn a_missing_disk_fails_the_whole_set() {
    let (_, result) = load(
        &[
            "https://a.example/hardwired-1.dms",
            "https://a.example/hardwired-2.adf",
            "https://a.example/hardwired.zip",
        ],
        &["hardwired-2.adf"],
    );
    assert_eq!(result.unwrap().file_name().unwrap(), "hardwired.zip");
}

/// Two differently named images may be one disk from two archives: Turmoil
/// by Sanity is on amigascne and in The Scene Archives. With the first dead,
/// the second loads on its own, and the dead one is not tried again.
#[test]
fn a_failed_set_falls_back_to_each_disk_alone() {
    let (tried, result) = load(
        &[
            "AmigascneFile:/Groups/S/Sanity/SANITY-Turmoil.dms",
            "SceneOrgFile:/mirrors/the_scene_archives/0694-turmoil.dms",
        ],
        &["SANITY-Turmoil.dms"],
    );
    assert_eq!(names(&result.unwrap()), vec!["0694-turmoil.dms"]);
    assert_eq!(tried.len(), 2, "{tried:?}");
}

/// An override naming one of a release's downloads narrows the list to it,
/// so the load fetches the demo rather than the soundtrack beside it. The
/// name is matched against the URL's own file name, whatever the scheme —
/// a demozoo db writes half its links as `SceneOrgFile:/…`.
#[test]
fn an_override_picks_the_download_it_names() {
    let listing = || {
        FileSource::Url(
            vec![
                "https://media.demozoo.org/music/tune.mp3",
                "SceneOrgFile:/parties/2000/mekka/inside.zip",
            ]
            .into(),
        )
    };

    let mut source = listing();
    // Written in whatever case the release's own docs use.
    source.pick_download("INSIDE.ZIP");
    let FileSource::Url(urls) = &source else {
        panic!("still a URL list, {source:?}")
    };
    assert_eq!(
        urls.as_slice(),
        ["SceneOrgFile:/parties/2000/mekka/inside.zip"]
    );

    // A name that matches nothing — a mirror renamed the file since the
    // override was written — leaves the list to be guessed at as before.
    let mut source = listing();
    source.pick_download("gone.zip");
    let FileSource::Url(urls) = &source else {
        panic!("still a URL list, {source:?}")
    };
    assert_eq!(urls.as_slice().len(), 2);
}

/// The name is matched against the end of the whole URL, so an override can
/// write as much of the path as it takes to tell two downloads apart when
/// their file names alone don't.
#[test]
fn an_override_can_name_the_directory_too() {
    let listing = || {
        FileSource::Url(
            vec![
                "https://files.scene.org/get/parties/1997/demo.zip",
                "https://files.scene.org/get/parties/1998/demo.zip",
            ]
            .into(),
        )
    };

    let mut source = listing();
    source.pick_download("1998/demo.zip");
    let FileSource::Url(urls) = &source else {
        panic!("still a URL list, {source:?}")
    };
    assert_eq!(
        urls.as_slice(),
        ["https://files.scene.org/get/parties/1998/demo.zip"]
    );

    // The bare file name matches both, and the first one wins.
    let mut source = listing();
    source.pick_download("demo.zip");
    let FileSource::Url(urls) = &source else {
        panic!("still a URL list, {source:?}")
    };
    assert_eq!(
        urls.as_slice(),
        ["https://files.scene.org/get/parties/1997/demo.zip"]
    );
}

/// The name has to match whole path components, not just a string tail.
#[test]
fn an_override_name_matches_at_a_path_boundary() {
    let mut source = FileSource::Url(
        vec![
            "https://files.scene.org/get/outside.zip",
            "https://files.scene.org/get/inside.zip",
        ]
        .into(),
    );
    source.pick_download("side.zip");
    let FileSource::Url(urls) = &source else {
        panic!("still a URL list, {source:?}")
    };
    assert_eq!(urls.as_slice().len(), 2);

    source.pick_download("inside.zip");
    let FileSource::Url(urls) = &source else {
        panic!("still a URL list, {source:?}")
    };
    assert_eq!(urls.as_slice(), ["https://files.scene.org/get/inside.zip"]);
}

/// Nothing to try is an error rather than a panic — an entry whose URLs all
/// got filtered away shouldn't take the process down.
#[test]
fn no_urls_is_an_error() {
    let (tried, result) = walk(&[], "demo.zip");
    assert!(tried.is_empty());
    assert!(result.is_err());
}

/// The rank is the third item of the `pouet` field. A release that is on
/// pouet but unranked leaves that item empty, and one that isn't there at
/// all has no field, so neither gets a rank to sort on.
#[test]
fn pouet_rank_comes_from_the_third_item() {
    let rank = |pouet: &'static str| GameInfo::new(&[("pouet", pouet)].into(), &[]).rank;
    assert_eq!(rank("17,828,1,8,1 5 11"), 1);
    assert_eq!(rank("0,146,382,,"), 382);
    assert_eq!(rank("0,1,,,"), 0);
    assert_eq!(rank("0,1"), 0);
    assert_eq!(rank(""), 0);
}

#[test]
fn pouet_field_gives_cdc_and_viewing_tip() {
    let info = GameInfo::new(&[("pouet", "17,828,1,8 15,1 5 11")].into(), &[]);
    assert_eq!(info.awards, Awards::new(17, true));
    let file = EmuFile {
        meta: [("pouet", "17,828,1,8 15 999,1 5 11")].into(),
        ..Default::default()
    };
    assert_eq!(
        file.get_wins().collect::<Vec<_>>(),
        [Award::BestDirection, Award::ViewingTip]
    );
    assert_eq!(
        file.get_nominees().collect::<Vec<_>>(),
        [Award::BestDemo, Award::BestEffects, Award::PublicsChoice]
    );
}

#[test]
fn compact_date_parses_partial_dates() {
    assert_eq!(CompactDate::parse("1995").unwrap().year(), 1995);
    assert_eq!(CompactDate::parse("2011-12").unwrap().year(), 2011);
    assert_eq!(CompactDate::parse("2011-12-31").unwrap().year(), 2011);
}

#[test]
fn compact_date_keeps_the_year_of_a_bad_month_or_day() {
    assert_eq!(
        CompactDate::parse("1995-??").unwrap(),
        CompactDate::new(1995, 0, 0).unwrap()
    );
    assert_eq!(
        CompactDate::parse("1995-13-01").unwrap(),
        CompactDate::new(1995, 0, 0).unwrap()
    );
    assert_eq!(
        CompactDate::parse("1995-03-xx").unwrap(),
        CompactDate::new(1995, 3, 0).unwrap()
    );
    assert!(CompactDate::parse("??").is_err());
}

#[test]
fn award_ids_round_trip() {
    for id in 0..100 {
        if let Some(award) = Award::from_id(id) {
            assert_eq!(award as u32, id);
        }
    }
    assert_eq!(Award::from_id(16), None);
}

#[test]
fn meta_later_keys_replace_earlier() {
    let mut meta: Meta = [("a", "1"), ("b", "2"), ("a", "3")].into();
    assert_eq!(meta.len(), 2);
    assert_eq!(meta.get("a"), Some("3"));
    meta.insert("b", "4");
    meta.insert_if_absent("b", "5");
    meta.insert_if_absent("c", "6");
    assert_eq!(
        meta.iter().collect::<Vec<_>>(),
        [("a", "3"), ("b", "4"), ("c", "6")]
    );
    assert!(!meta.contains_key("d"));
}

#[test]
fn viable_downloads_drop_extras_and_keep_each_url_once() {
    let urls = [
        "http://x/demo.d64",
        "http://x/demo.zip",
        "http://x/tune.sid",
        "http://x/info.pdf",
        "http://x/other.d64",
    ];
    assert_eq!(
        viable_downloads(&urls),
        ["http://x/demo.d64", "http://x/other.d64", "http://x/demo.zip"]
    );
}

#[test]
fn an_overrides_url_goes_before_the_download_it_names() {
    let mut over = Override { download: Some("b.zip"), ..Default::default() };
    let has = |over: &Override, wanted: &str| {
        let mut source = FileSource::Url(vec!["https://x.org/a.zip", "https://x.org/b.zip"].into());
        source.apply_override(over);
        let FileSource::Url(urls) = &source else { panic!("{source:?}") };
        assert_eq!(urls.as_slice(), [wanted]);
    };
    has(&over, "https://x.org/b.zip");
    over.download_url = Some("https://y.org/c.zip");
    has(&over, "https://y.org/c.zip");
}
