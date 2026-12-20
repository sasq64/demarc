//! The settings page's choices, kept in the activity's `SharedPreferences` on
//! Android.

use std::sync::Mutex;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Settings {
    pub hide_ai: bool,
    pub autoplay: bool,
    pub crt: bool,
    pub fast_load: bool,
    pub disk_sound: bool,
    /// In VR: every other frame of the display is black.
    pub black_frames: bool,
    /// In VR: the CRT shader gives twice the light.
    pub bright: bool,
    /// In VR: the real room around the monitor, not the drawn one.
    pub mixed_reality: bool,
    /// In VR: hands work when the controllers are put down.
    pub hand_tracking: bool,
}

impl Settings {
    const DEFAULT: Self = Self {
        hide_ai: false,
        autoplay: false,
        crt: true,
        fast_load: true,
        disk_sound: true,
        black_frames: false,
        bright: false,
        mixed_reality: true,
        hand_tracking: false,
    };
}

impl Default for Settings {
    fn default() -> Self {
        Self::DEFAULT
    }
}

static CURRENT: Mutex<Settings> = Mutex::new(Settings::DEFAULT);

pub fn get() -> Settings {
    *CURRENT.lock().unwrap()
}

pub fn set(settings: Settings) {
    *CURRENT.lock().unwrap() = settings;
    database::csdb_latest::set_hide_ai(settings.hide_ai);
    #[cfg(target_os = "android")]
    android::save(settings);
}

/// Reads the stored settings; call once the activity is known.
#[cfg(target_os = "android")]
pub fn load() {
    let settings = android::load();
    *CURRENT.lock().unwrap() = settings;
    database::csdb_latest::set_hide_ai(settings.hide_ai);
}

#[cfg(target_os = "android")]
mod android {
    use jni::JNIEnv;
    use jni::JavaVM;
    use jni::objects::{JObject, JValue};

    use super::Settings;

    fn with_activity(f: impl FnOnce(&mut JNIEnv, &JObject) -> jni::errors::Result<()>) {
        let Some(app) = crate::web::app() else {
            return;
        };
        let result = (|| -> jni::errors::Result<()> {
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
        if let Err(e) = result {
            tracing::warn!("Settings: {e}");
        }
    }

    fn fields(s: &mut Settings) -> [(&'static str, &mut bool); 9] {
        [
            ("hide_ai", &mut s.hide_ai),
            ("autoplay", &mut s.autoplay),
            ("crt", &mut s.crt),
            ("fast_load", &mut s.fast_load),
            ("disk_sound", &mut s.disk_sound),
            ("black_frames", &mut s.black_frames),
            ("bright", &mut s.bright),
            ("mixed_reality", &mut s.mixed_reality),
            ("hand_tracking", &mut s.hand_tracking),
        ]
    }

    pub(super) fn load() -> Settings {
        let mut settings = Settings::default();
        with_activity(|env, activity| {
            for (key, value) in fields(&mut settings) {
                let name = env.new_string(key)?;
                *value = env
                    .call_method(
                        activity,
                        "getSetting",
                        "(Ljava/lang/String;Z)Z",
                        &[(&name).into(), JValue::Bool((*value).into())],
                    )?
                    .z()?;
            }
            Ok(())
        });
        settings
    }

    pub(super) fn save(mut settings: Settings) {
        with_activity(|env, activity| {
            for (key, value) in fields(&mut settings) {
                let name = env.new_string(key)?;
                env.call_method(
                    activity,
                    "putSetting",
                    "(Ljava/lang/String;Z)V",
                    &[(&name).into(), JValue::Bool((*value).into())],
                )?;
            }
            Ok(())
        });
    }
}
