//! The VR app in a window on the desktop: `demarc-vr [csdb.txt]`.

#[cfg(target_os = "android")]
fn main() {}

#[cfg(not(target_os = "android"))]
fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let mut dbs: Vec<_> = std::env::args_os().skip(1).map(Into::into).collect();
    if dbs.is_empty() {
        dbs = vec!["demodb/csdb.txt".into(), "demodb/demozoo-mini.txt".into()];
    }
    mini_player::player::use_local_dir();
    demarc_vr::run(&mut demarc_vr::VrApp::new(dbs, None))
}
