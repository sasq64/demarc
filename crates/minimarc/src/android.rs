//! The activity, and calling into it.

use std::sync::OnceLock;

use jni::objects::JObject;
use jni::{JNIEnv, JavaVM};
use winit::platform::android::activity::AndroidApp;

static APP: OnceLock<AndroidApp> = OnceLock::new();

pub fn set_app(app: AndroidApp) {
    let _ = APP.set(app);
}

pub fn app() -> Option<&'static AndroidApp> {
    APP.get()
}

/// What `f` gives with the activity. `what` is for the log when it fails.
pub fn with_activity<T>(
    what: &str,
    f: impl FnOnce(&mut JNIEnv, &JObject) -> jni::errors::Result<T>,
) -> Option<T> {
    let app = app()?;
    let result = (|| {
        // SAFETY: both pointers stay valid for as long as the activity.
        let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast())? };
        let activity = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
        let mut env = vm.attach_current_thread()?;
        let result = f(&mut env, &activity);
        if result.is_err() {
            let _ = env.exception_clear();
        }
        result
    })();
    result.inspect_err(|e| tracing::warn!("{what}: {e}")).ok()
}
