use super::*;
use crate::documents::Layout;

fn looks(text: &str) -> Looks {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("layout.toml"), text).unwrap();
    Looks::read(dir.path())
}

#[test]
fn a_pattern_is_for_whole_names() {
    let is = |own: &str, name: &str| pattern(own).unwrap().is_match(name);
    assert!(is("dmz*pdf", "DMZ198601.pdf") && is("*", "x.pdf") && is("x (1 of 2)+[a].cbz", "x (1 of 2)+[a].cbz"));
    assert!(is("dmz??.pdf", "dmz86.pdf") && !is("dmz??.pdf", "dmz1986.pdf"));
    assert!(!is("dmz*pdf", "a dmz.pdf") && !is("dmz*", "a.dmz") && !is("a.pdf", "axpdf") && !is("a.pdf", "a.pdf2"));
}

#[test]
fn a_later_section_goes_over_an_earlier_one() {
    let looks = looks(
        "[dmz]\npattern = \"dmz*pdf\"\nlayout = \"Datormagazin\"\nmagazine = true\n[dmz.pages]\nthickness = 0.1\nglossy = 0.5\n\
         [flat]\npattern = [\"dmz9*\", \"other.pdf\"]\nlayout = \"Flat\"\n[flat.pages]\nglossy = 0.25\n\
         [nothing]\nmagazine = true\n[wrong]\npattern = \"wrong.pdf\"\nnone = 1",
    );
    let of = |name: &str| {
        let look = looks.of(Path::new(name));
        (look.layout, look.magazine, look.pages.thickness(), look.pages.gloss())
    };
    assert_eq!(of("dmz86.pdf"), (Some(Layout::Datormagazin), Some(true), Some(0.1 / 1000.0), Some(0.5)));
    assert_eq!(of("dmz91.pdf"), (None, Some(true), Some(0.1 / 1000.0), Some(0.25)));
    assert_eq!(of("other.pdf"), (None, None, None, Some(0.25)));
    assert_eq!(of("x.pdf"), (None, None, None, None));
    assert_eq!(of("wrong.pdf"), (None, None, None, None));
}

#[test]
fn the_toml_beside_a_file_goes_over_the_sections() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("b.toml"), "[pages]\nglossy = 0.25\n[release]\ntitle = \"B\"").unwrap();
    let looks = looks("[all]\npattern = \"*.pdf\"\nmagazine = true\npages.glossy = 0.5\npages.thickness = 0.1");
    let of = |name: &str| {
        let look = looks.of(&dir.path().join(name));
        (look.magazine, look.pages.thickness(), look.pages.gloss())
    };
    assert_eq!(of("a.pdf"), (Some(true), Some(0.1 / 1000.0), Some(0.5)));
    assert_eq!(of("b.pdf"), (Some(true), Some(0.1 / 1000.0), Some(0.25)));
}

#[test]
fn no_layout_file_says_nothing() {
    assert!(Looks::read(Path::new("/none")).of(Path::new("x.pdf")).magazine.is_none());
    assert!(looks("not = = toml").of(Path::new("x.pdf")).magazine.is_none());
}

#[test]
fn each_directory_is_a_holder() {
    let dir = tempfile::tempdir().unwrap();
    for name in ["b", "a/inner", ".c"] {
        std::fs::create_dir_all(dir.path().join(name)).unwrap();
    }
    std::fs::write(dir.path().join("a/container.toml"), "label = \"Two words\"\ncolor = \"#ff8000\"").unwrap();
    std::fs::write(dir.path().join("b/container.toml"), "label = 3").unwrap();
    let all = holders(dir.path());
    let all: Vec<_> = all.iter().map(|h| (h.label.as_str(), h.color)).collect();
    assert_eq!(all, [("Two words", Some([255, 128, 0])), ("b", None)]);
    assert_eq!(holder(dir.path().join("a")).text_direction, TextDirection::Down);
    assert!(holders(&dir.path().join("none")).is_empty());
}

#[test]
fn a_directory_of_directories_is_a_group() {
    let dir = tempfile::tempdir().unwrap();
    for name in ["Z", "Sink/90s", "Sink/80s/inner", "Sink/Deep/x", "Amiga", "Sink.b", "Games/Zork"] {
        std::fs::create_dir_all(dir.path().join(name)).unwrap();
    }
    std::fs::write(dir.path().join("Sink/80s/1.pdf"), "").unwrap();
    std::fs::write(dir.path().join("Games/Zork/container.toml"), "type = \"book\"\nsize = [180, 230, 35]").unwrap();
    let all: Vec<_> = holders(dir.path()).into_iter().map(|h| h.dir.strip_prefix(dir.path()).unwrap().to_owned()).collect();
    assert_eq!(all, ["Amiga", "Sink/80s", "Sink/90s", "Sink/Deep/x", "Sink.b", "Z"].map(PathBuf::from));
    assert_eq!(packages(dir.path()).len(), 1);
}

#[test]
fn a_design_is_written_and_read_back() {
    let dir = tempfile::tempdir().unwrap();
    let parent = dir.path();
    std::fs::create_dir(parent.join("Games")).unwrap();
    let design = Design {
        what: What::Box525,
        color: [170, 35, 35],
        label_type: LabelType::Vertical,
        label_color: [45, 85, 180],
        text_direction: TextDirection::Across,
        text: "Games".into(),
        font: 2,
    };
    // Not over the one that is there.
    let made = create(parent, &design).unwrap();
    assert_eq!(made, parent.join("Games (2)"));
    let unnamed = create(parent, &Design { text: "a/b".into(), what: What::Holder, ..design.clone() }).unwrap();
    assert_eq!(unnamed, parent.join("a_b"));
    assert!(!std::fs::read_to_string(unnamed.join("container.toml")).unwrap().contains("size"));
    assert_eq!(holder(unnamed).text_direction, TextDirection::Across);
    let own = holder(made.clone());
    assert_eq!((own.label.as_str(), own.color, own.big), ("Games", Some([170, 35, 35]), Some(true)));
    assert_eq!((own.label_type, own.label_color, own.font), (LabelType::Vertical, Some([45, 85, 180]), 2));
    write(&made, &Design { what: What::Box35, text: "New".into(), ..design }).unwrap();
    let own = holder(made);
    assert_eq!((own.label.as_str(), own.big), ("New", Some(false)));
}
