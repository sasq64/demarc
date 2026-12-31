//! The desktop and iOS `main`: `minimarc [csdb.txt]`.

use anyhow::Result;

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    #[cfg(target_os = "ios")]
    let dbs = mini_player::player::ios_setup()?;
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
    mini_player::player::use_local_dir();
    winit::event_loop::EventLoop::new()?.run_app(&mut minimarc::App::new(dbs, None))?;
    Ok(())
}
