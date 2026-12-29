use super::*;

/// The files by their paths, and what is in each.
fn tree(files: &[(&str, &str)]) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let books = books(dir.path());
    for (name, text) in files {
        let path = books.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    (dir, books)
}

fn text(path: PathBuf) -> String {
    std::fs::read_to_string(path).unwrap()
}

#[test]
fn directories_are_holders_but_for_the_desk() {
    let layout = "[container]\nlabel = \"Two words\"\ncolor = \"#ff8000\"";
    let (_dir, books) =
        tree(&[("b/x.pdf", ""), ("a/layout.toml", layout), ("Desk/y.pdf", ""), (".c/z.pdf", ""), ("w.pdf", "")]);
    let all = holders(&books);
    let all: Vec<_> = all.iter().map(|h| (h.label.as_str(), h.color, documents(&h.dir).len())).collect();
    assert_eq!(all, [("Two words", Some([255, 128, 0]), 0), ("b", None, 1)]);
    assert_eq!(documents(&books), [books.join("w.pdf")]);
    assert!(holders(&books.join("none")).is_empty());
}

#[test]
fn only_the_innermost_directories_are_holders() {
    let outer = "layout = \"Datormagazin\"\n[pages]\nglossy = 0.5\n[spine]\nfont = \"f.ttf\"\n\
                 [container]\nlabel = \"x\"\ncolor = \"#ff8000\"";
    let (_dir, books) = tree(&[
        ("layout.toml", "[pages]\nthickness = 0.1"),
        ("a/layout.toml", outer),
        ("a/86/x.pdf", ""),
        ("a/87/deep/y.pdf", ""),
        ("a/87/layout.toml", "[pages]\nglossy = 0.25"),
        ("a/.git/z.pdf", ""),
        ("b/.git/z.pdf", ""),
        ("Desk/c/z.pdf", ""),
    ]);
    let all = holders(&books);
    let dirs: Vec<_> = all.iter().map(|h| h.dir.strip_prefix(&books).unwrap().to_str().unwrap()).collect();
    assert_eq!(dirs, ["a/86", "a/87/deep", "b"]);
    let labels: Vec<_> = all.iter().map(|h| (h.label.as_str(), h.color)).collect();
    let orange = Some([255, 128, 0]);
    assert_eq!(labels, [("86", orange), ("deep", orange), ("b", None)]);
    let deep = look(&books.join("a/87/deep/y.pdf"));
    assert!(deep.layout.is_some());
    assert_eq!((deep.pages.gloss(), deep.pages.thickness()), (Some(0.25), None));
    assert!(shared(&books.join("a/87/deep")).to_string().contains("\"../../f.ttf\""));
    // Boxes are not nested.
    assert_eq!(boxes(&books.join("a")).len(), 2);
}

#[test]
fn a_flat_magazine_is_not_folded_as_the_others_are() {
    let (_dir, books) = tree(&[
        ("a/layout.toml", "layout = \"Datormagazin\""),
        ("a/91/layout.toml", "layout = \"Flat\""),
        ("a/91/x.pdf", ""),
        ("a/90/y.toml", "layout = \"Flat\""),
    ]);
    assert!(look(&books.join("a/91/x.pdf")).layout.is_none());
    assert!(look(&books.join("a/90/y.pdf")).layout.is_none());
    assert!(look(&books.join("a/90/z.pdf")).layout.is_some());
    let to = move_to(&books, &books.join("a/91/x.pdf"), &books.join("a/90")).unwrap();
    assert!(look(&to).layout.is_none());
}

#[test]
fn a_magazine_goes_from_a_nested_holder_and_back() {
    let (_dir, books) = tree(&[("a/layout.toml", "layout = \"Datormagazin\""), ("a/86/x.pdf", "")]);
    let to = move_to(&books, &books.join("a/86/x.pdf"), &desk(&books)).unwrap();
    let there = look(&to);
    assert_eq!((there.magazine, there.layout.is_some()), (Some(true), true));
    move_to(&books, &to, &books.join("a/86")).unwrap();
    assert!(books.join("a/86/x.pdf").exists() && !books.join("a/86/x.toml").exists());
}

#[test]
fn a_file_goes_over_its_directory() {
    let (_dir, books) = tree(&[
        ("a/layout.toml", "layout = \"Datormagazin\"\n[pages]\nthickness = 0.1\nglossy = 0.5\n[container]\nlabel = \"x\""),
        ("a/x.toml", "[pages]\nglossy = 0.25"),
    ]);
    let look = look(&books.join("a/x.pdf"));
    assert!(look.layout.is_some());
    assert_eq!((look.pages.gloss(), look.pages.thickness()), (Some(0.25), Some(0.1 / 1000.0)));
    assert!(look.container.label.is_none());
}

#[test]
fn a_magazine_goes_to_the_desk_and_back_as_it_was() {
    let (_dir, books) = tree(&[
        ("a/layout.toml", "[pages]\nthickness = 0.1\n[container]\nlabel = \"x\""),
        ("a/x.pdf", "the pages"),
        ("b/y.pdf", ""),
    ]);
    let desk = desk(&books);
    let to = move_to(&books, &books.join("a/x.pdf"), &desk).unwrap();
    assert_eq!((to.clone(), text(to.clone()).as_str()), (desk.join("x.pdf"), "the pages"));
    assert!(!books.join("a/x.pdf").exists());
    let there = look(&to);
    assert_eq!((there.magazine, there.pages.thickness()), (Some(true), Some(0.1 / 1000.0)));
    assert!(there.container.label.is_none());
    let back = move_to(&books, &to, &books.join("a")).unwrap();
    assert_eq!(text(back), "the pages");
    assert!(!books.join("a/x.toml").exists() && !desk.join("x.toml").exists());
    // Without a word about it anywhere.
    let to = move_to(&books, &books.join("b/y.pdf"), &desk).unwrap();
    assert_eq!(look(&to).magazine, Some(true));
    move_to(&books, &to, &books.join("a")).unwrap();
    assert!(!books.join("a/y.toml").exists());
}

#[test]
fn a_book_takes_its_own_file_along() {
    let own = "# Mine\n[pages]\nthickness = 0.1\n";
    let (_dir, books) = tree(&[("x.pdf", ""), ("x.toml", own), ("y.pdf", ""), ("y.toml", "[spine]\nfont = \"f.ttf\"")]);
    let desk = desk(&books);
    move_to(&books, &books.join("x.pdf"), &desk).unwrap();
    assert_eq!(text(desk.join("x.toml")), own);
    assert!(!books.join("x.toml").exists());
    let to = move_to(&books, &books.join("y.pdf"), &desk).unwrap();
    assert!(text(desk.join("y.toml")).contains("../f.ttf"));
    move_to(&books, &to, &books).unwrap();
    assert!(text(books.join("y.toml")).contains("\"f.ttf\""));
}

#[test]
fn nothing_is_written_over_or_lost() {
    let (_dir, books) = tree(&[("a/x.pdf", "new"), ("a/x.toml", "not = = toml"), ("Desk/x.pdf", "old")]);
    let to = move_to(&books, &books.join("a/x.pdf"), &desk(&books)).unwrap();
    assert_eq!(to, books.join("Desk/x (2).pdf"));
    assert_eq!((text(to), text(books.join("Desk/x.pdf"))), ("new".into(), "old".into()));
    assert_eq!(text(books.join("a/x.toml")), "not = = toml");
    assert!(move_to(&books, &books.join("a/gone.pdf"), &books).is_err());
}

#[test]
fn a_design_is_written_and_read_back() {
    let (_dir, books) = tree(&[("Games/layout.toml", "[pages]\nglossy = 0.5\n[container]\nlabel = \"old\"")]);
    let design = Design {
        what: What::Box525,
        color: [170, 35, 35],
        label_type: LabelType::Vertical,
        label_color: [45, 85, 180],
        text: "Games".into(),
        font: 2,
    };
    // Not over the one that is there, nor as the desk's.
    let dir = create(&books, &design).unwrap();
    assert_eq!(dir, books.join("Games (2)"));
    let made = create(&books, &Design { text: " Desk ".into(), ..design.clone() }).unwrap();
    assert_eq!(made, books.join("Desk (2)"));
    let unnamed = create(&books, &Design { text: "a/b".into(), what: What::Holder, ..design.clone() }).unwrap();
    assert_eq!(unnamed, books.join("a_b"));
    assert!(!text(unnamed.join("layout.toml")).contains("size"));
    let own = holder(dir);
    assert_eq!((own.label.as_str(), own.color, own.big), ("Games", Some([170, 35, 35]), Some(true)));
    assert_eq!((own.label_type, own.label_color, own.font), (LabelType::Vertical, Some([45, 85, 180]), 2));
    // What else the file says stays.
    write(&books.join("Games"), &Design { what: What::Box35, text: "New".into(), ..design }).unwrap();
    let own = holder(books.join("Games"));
    assert_eq!((own.label.as_str(), own.big), ("New", Some(false)));
    assert_eq!(look(&books.join("Games/x.pdf")).pages.gloss(), Some(0.5));
}
