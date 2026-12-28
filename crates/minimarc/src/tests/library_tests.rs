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
