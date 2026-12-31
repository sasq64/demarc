//! `minimarc` — demarc cut down to one thing: browsing the csdb database and
//! playing what is picked in VICE, in a window or on a phone. What it does is in
//! `mini-player`; see `docs/ANDROID.md`.

mod window;

pub use window::App;

/// What `android-activity`'s NativeActivity glue calls on its own thread, in
/// place of `main`. Declared `extern "Rust"` there, so no `extern "C"` here.
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub fn android_main(app: winit::platform::android::activity::AndroidApp) {
    use winit::platform::android::EventLoopBuilderExtAndroid;
    mini_player::player::run_android(app, |app, dbs, data| {
        let event_loop = winit::event_loop::EventLoop::builder().with_android_app(app).build()?;
        Ok(event_loop.run_app(&mut App::new(dbs, Some(data)))?)
    })
}
