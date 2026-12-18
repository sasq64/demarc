use super::*;

fn manifest(entries: &[(&str, &str, &str)]) -> Manifest {
    Manifest {
        files: entries
            .iter()
            .map(|(asset, sha, updated)| {
                (
                    asset.to_string(),
                    Entry {
                        sha256: sha.to_string(),
                        updated: updated.to_string(),
                    },
                )
            })
            .collect(),
    }
}

#[test]
fn only_missing_or_changed_dbs_are_outdated() {
    let dir = tempfile::tempdir().unwrap();
    let remote = manifest(&[
        ("android-csdb.txt.gz", "a", "2026-12-01T00:00:00Z"),
        ("android-demozoo.txt.gz", "b", "2026-12-02T00:00:00Z"),
        ("csdb.txt.gz", "c", "2026-12-02T00:00:00Z"),
    ]);
    assert_eq!(outdated(&remote, &Manifest::default(), dir.path()).len(), 2);

    std::fs::write(dir.path().join("csdb.txt"), "").unwrap();
    std::fs::write(dir.path().join("demozoo-mini.txt"), "").unwrap();
    let local = manifest(&[
        ("android-csdb.txt.gz", "a", "2026-12-01T00:00:00Z"),
        ("android-demozoo.txt.gz", "old", "2026-11-01T00:00:00Z"),
    ]);
    assert_eq!(
        outdated(&remote, &local, dir.path()),
        vec![("android-demozoo.txt.gz", "demozoo-mini.txt")]
    );

    std::fs::remove_file(dir.path().join("csdb.txt")).unwrap();
    assert_eq!(outdated(&remote, &local, dir.path()).len(), 2);
}

#[test]
fn last_updated_is_the_newest_day() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(last_updated(dir.path()), None);
    let local = manifest(&[
        ("android-csdb.txt.gz", "a", "2026-12-01T04:00:00Z"),
        ("android-demozoo.txt.gz", "b", "2026-12-17T04:00:00Z"),
    ]);
    std::fs::write(
        dir.path().join(LOCAL_MANIFEST),
        serde_json::to_vec(&local).unwrap(),
    )
    .unwrap();
    assert_eq!(last_updated(dir.path()).as_deref(), Some("2026-12-17"));
}
