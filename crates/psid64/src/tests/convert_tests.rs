use super::*;
use md5::{Digest, Md5};
use std::path::{Path, PathBuf};

fn hvsc() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata/hvsc")
}

fn psid64_for(case: &str) -> Psid64 {
    let root = hvsc();
    match case {
        "default" => Psid64::default(),
        "blank" => Psid64 {
            blank_screen: true,
            ..Psid64::default()
        },
        "nodriver" => Psid64 {
            no_driver: true,
            ..Psid64::default()
        },
        "theme" => Psid64 {
            theme: Theme::Mondriaan,
            initial_song: 2,
            ..Psid64::default()
        },
        "hvsc" => {
            let lengths = std::fs::read_to_string(root.join("DOCUMENTS/Songlengths.md5")).unwrap();
            let sidid = std::fs::read_to_string(root.join("sidid.cfg")).unwrap();
            Psid64 {
                use_global_comment: true,
                stil: Some(Stil::load(&root).unwrap()),
                songlengths: Some(SongLengths::parse(&lengths)),
                sid_id: SidId::parse(&sidid),
                ..Psid64::default()
            }
        }
        _ => panic!("unknown case {case}"),
    }
}

/// The MD5s in `expected.txt` are of the output of the original C++ psid64.
#[test]
fn output_matches_original_psid64() {
    let expected = include_str!("../../testdata/expected.txt");
    for line in expected.lines() {
        let [name, case, md5] = line.split(' ').collect::<Vec<_>>()[..] else {
            panic!("bad line {line}");
        };
        let sid = std::fs::read(hvsc().join(format!("MUSICIANS/T/Test/{name}.sid"))).unwrap();
        let hvsc_path = format!("/MUSICIANS/T/Test/{name}.sid");
        let prg = psid64_for(case)
            .convert(&sid, Some(&hvsc_path))
            .unwrap()
            .prg;
        let got: String = Md5::digest(&prg)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(got, md5, "{name} {case}");
    }
}

#[test]
fn memory_map_lists_blocks_in_order() {
    let sid = std::fs::read(hvsc().join("MUSICIANS/T/Test/Full.sid")).unwrap();
    let map = Psid64::default().convert(&sid, None).unwrap().memory_map;
    let map: Vec<_> = map
        .iter()
        .map(|e| (e.start, e.end, e.description))
        .collect();
    assert_eq!(
        map,
        [
            (0x0400, 0xa000, "Music data"),
            (0xc000, 0xc400, "Character set"),
            (0xc400, 0xc8fb, "Driver code"),
            (0xcc00, 0xcfe8, "Screen"),
        ]
    );
}

#[test]
fn no_free_memory_is_an_error() {
    let mut sid = std::fs::read(hvsc().join("MUSICIANS/T/Test/Simple.sid")).unwrap();
    // Relocation start page 0xff: the tune leaves no page free.
    sid[0x78] = 0xff;
    let result = Psid64::default().convert(&sid, None);
    assert!(matches!(result, Err(Error::NotEnoughC64Memory)));
}
