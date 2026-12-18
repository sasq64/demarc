//! The databases, downloaded from the `demodb` release that
//! `.github/workflows/demodb.yml` rebuilds daily, rather than packaged.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

const BASE: &str = "https://github.com/sasq64/demarc/releases/download/demodb/";

/// Release asset, and the name it is saved under.
pub const DBS: [(&str, &str); 2] = [
    ("android-csdb.txt.gz", "csdb.txt"),
    ("android-demozoo.txt.gz", "demozoo-mini.txt"),
];

/// The entries of the release's manifest that are on disk.
const LOCAL_MANIFEST: &str = "dbs.json";

#[derive(Serialize, Deserialize, Default)]
struct Manifest {
    #[serde(default)]
    files: BTreeMap<String, Entry>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq)]
struct Entry {
    sha256: String,
    #[serde(default)]
    updated: String,
}

fn get(url: &str) -> Result<ureq::Body> {
    let response = ureq::get(url)
        .config()
        .timeout_connect(Some(Duration::from_secs(5)))
        .timeout_recv_response(Some(Duration::from_secs(10)))
        .build()
        .call()
        .with_context(|| format!("{url} failed"))?;
    Ok(response.into_body())
}

fn read_local(dir: &Path) -> Manifest {
    std::fs::read(dir.join(LOCAL_MANIFEST))
        .ok()
        .and_then(|data| serde_json::from_slice(&data).ok())
        .unwrap_or_default()
}

/// The dbs in `remote` that are missing under `dir` or differ from `local`.
fn outdated(remote: &Manifest, local: &Manifest, dir: &Path) -> Vec<(&'static str, &'static str)> {
    DBS.into_iter()
        .filter(|(asset, name)| {
            remote.files.get(*asset).is_some_and(|entry| {
                !dir.join(name).is_file() || local.files.get(*asset) != Some(entry)
            })
        })
        .collect()
}

/// Download the dbs the release has newer than `dir`; true if any were.
pub fn sync(dir: &Path) -> Result<bool> {
    let data = get(&format!("{BASE}manifest.json"))?.read_to_vec()?;
    let remote: Manifest = serde_json::from_slice(&data).context("bad manifest.json")?;
    let mut local = read_local(dir);
    let todo = outdated(&remote, &local, dir);
    for &(asset, name) in &todo {
        tracing::info!("Downloading {asset}");
        let tmp = dir.join(format!("{name}.tmp"));
        let mut body = get(&format!("{BASE}{asset}"))?;
        let mut gz = flate2::read::GzDecoder::new(body.as_reader());
        let mut out = std::fs::File::create(&tmp)?;
        std::io::copy(&mut gz, &mut out).with_context(|| format!("{asset} failed"))?;
        drop(out);
        std::fs::rename(&tmp, dir.join(name))?;
        local
            .files
            .insert(asset.into(), remote.files[asset].clone());
        std::fs::write(dir.join(LOCAL_MANIFEST), serde_json::to_vec(&local)?)?;
    }
    Ok(!todo.is_empty())
}

/// The day the newest of the dbs under `dir` changed, as `2026-12-18`.
pub fn last_updated(dir: &Path) -> Option<String> {
    let local = read_local(dir);
    let newest = local.files.values().map(|e| &e.updated).max()?;
    Some(newest.split('T').next().unwrap_or(newest).to_owned())
}

#[cfg(test)]
#[path = "tests/dbsync_tests.rs"]
mod tests;
