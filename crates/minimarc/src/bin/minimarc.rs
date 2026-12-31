//! The desktop and iOS `main`: `minimarc [csdb.txt]`. With the feature `quest`, the VR
//! app in a window.

use anyhow::Result;

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    #[cfg(target_os = "ios")]
    let dbs = minimarc::player::ios_setup()?;
    #[cfg(not(target_os = "ios"))]
    let dbs = {
        let args: Vec<_> = std::env::args_os().skip(1).map(Into::into).collect();
        if args.is_empty() {
            vec!["demodb/csdb.txt".into(), "demodb/demozoo-mini.txt".into()]
        } else {
            args
        }
    };
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    minimarc::player::use_local_dir();
    #[cfg(all(feature = "quest", not(target_os = "android")))]
    minimarc::player::run_vr(&mut minimarc::player::VrApp::new(dbs, None))?;
    #[cfg(any(not(feature = "quest"), target_os = "android"))]
    winit::event_loop::EventLoop::new()?.run_app(&mut minimarc::player::App::new(dbs, None))?;
    Ok(())
}
