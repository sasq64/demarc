//! The settings page's choices, kept in the activity's `SharedPreferences` on
//! Android.

use std::sync::Mutex;

/// The model around the screen in VR.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Monitor {
    Commodore,
    Cm14,
    Tv,
    C1702,
    C1950,
    Sc1224,
}

impl Monitor {
    pub const ALL: [Self; 6] = [Self::Commodore, Self::Cm14, Self::Tv, Self::C1702, Self::C1950, Self::Sc1224];

    pub fn name(self) -> &'static str {
        match self {
            Self::Commodore => "Commodore 1084",
            Self::Cm14 => "Color Display CM-14",
            Self::Tv => "Color Television CT-17",
            Self::C1702 => "Commodore 1702",
            Self::C1950 => "Commodore 1950",
            Self::Sc1224 => "Atari SC1224",
        }
    }

    /// In `models/objects.json`.
    #[cfg(any(test, feature = "quest"))]
    pub fn id(self) -> &'static str {
        match self {
            Self::Commodore => "1084",
            Self::Cm14 => "cm14",
            Self::Tv => "tv",
            Self::C1702 => "1702",
            Self::C1950 => "1950",
            Self::Sc1224 => "sc1224",
        }
    }

    /// The one `by` places further on, around the end.
    pub fn step(self, by: i32) -> Self {
        Self::ALL[(self as i32 + by).rem_euclid(Self::ALL.len() as i32) as usize]
    }
}

/// The computer in front of it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Keyboard {
    C64,
    A1200,
    Spectrum,
    AtariXl,
    AtariSt,
    Pc,
}

impl Keyboard {
    pub const ALL: [Self; 6] = [Self::C64, Self::A1200, Self::Spectrum, Self::AtariXl, Self::AtariSt, Self::Pc];

    pub fn name(self) -> &'static str {
        match self {
            Self::C64 => "Commodore 64",
            Self::A1200 => "Amiga 1200",
            Self::Spectrum => "ZX Spectrum",
            Self::AtariXl => "Atari XL",
            Self::AtariSt => "Atari ST",
            Self::Pc => "IBM PS/2",
        }
    }

    /// In `models/objects.json`.
    #[cfg(any(test, feature = "quest"))]
    pub fn id(self) -> &'static str {
        match self {
            Self::C64 => "c64",
            Self::A1200 => "a1200",
            Self::Spectrum => "spectrum",
            Self::AtariXl => "atari800xl",
            Self::AtariSt => "atarist",
            Self::Pc => "modelm",
        }
    }

    /// The one `by` places further on, around the end.
    pub fn step(self, by: i32) -> Self {
        Self::ALL[(self as i32 + by).rem_euclid(Self::ALL.len() as i32) as usize]
    }
}

/// What the setup picker shows, one of its kind.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Setup {
    Monitor(Monitor),
    Keyboard(Keyboard),
}

impl Setup {
    pub fn name(self) -> &'static str {
        match self {
            Self::Monitor(monitor) => monitor.name(),
            Self::Keyboard(keyboard) => keyboard.name(),
        }
    }

    /// The one `by` places further on, around the end.
    pub fn step(self, by: i32) -> Self {
        match self {
            Self::Monitor(monitor) => Self::Monitor(monitor.step(by)),
            Self::Keyboard(keyboard) => Self::Keyboard(keyboard.step(by)),
        }
    }
}

/// Where one sits in VR, when not in one's own room.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Location {
    Room,
    /// At the crew's table in the middle of a demo party's hall.
    Tower,
    /// At a table among the others there.
    Floor,
}

impl Location {
    pub const ALL: [Self; 3] = [Self::Room, Self::Tower, Self::Floor];

    pub fn name(self) -> &'static str {
        match self {
            Self::Room => "Room",
            Self::Tower => "Party, on the tower",
            Self::Floor => "Party, on the floor",
        }
    }

    /// What has the picture there, in `models/objects.json`, if not the monitor.
    #[cfg(any(test, feature = "quest"))]
    pub fn screen(self) -> Option<&'static str> {
        match self {
            Self::Room => None,
            Self::Tower => Some("bigscreen"),
            Self::Floor => Some("bigscreen_floor"),
        }
    }

    /// The one `by` places further on, around the end.
    pub fn step(self, by: i32) -> Self {
        Self::ALL[(self as i32 + by).rem_euclid(Self::ALL.len() as i32) as usize]
    }
}

/// What draws the things in VR.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shader {
    /// By the GPU.
    Auto,
    Full,
    Cheap,
}

impl Shader {
    pub const ALL: [Self; 3] = [Self::Auto, Self::Full, Self::Cheap];

    pub fn name(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::Full => "Full",
            Self::Cheap => "Cheap",
        }
    }
}

/// How many samples a pixel can have.
pub const MSAA: [i32; 3] = [1, 2, 4];
/// The eyes' sizes, in percent of what the headset recommends.
pub const RESOLUTIONS: [i32; 11] = [50, 60, 70, 80, 90, 100, 110, 120, 130, 140, 150];
/// In Hz, 0 being the one that fits what is shown.
pub const REFRESH_RATES: [i32; 5] = [0, 72, 80, 90, 120];

/// The one `by` places further on, if there is one.
pub fn step<T: Copy + PartialEq>(all: &[T], value: T, by: i32) -> T {
    let at = all.iter().position(|own| *own == value).unwrap_or(0) as i32;
    all[(at + by).clamp(0, all.len() as i32 - 1) as usize]
}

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
    /// In mixed reality: the room's light on the monitor, in percent.
    pub room_brightness: i32,
    pub monitor: Monitor,
    pub keyboard: Keyboard,
    /// In VR, without mixed reality.
    pub location: Location,
    /// In VR: fingers work when the controllers are put down.
    pub hand_tracking: bool,
    /// In VR: the sound comes from the monitor.
    pub spatial_audio: bool,
    /// In VR: more rays at the edges of the shadows on the desk.
    pub fine_shadows: bool,
    /// The rest are how VR is drawn.
    pub shader: Shader,
    /// One of `MSAA`.
    pub msaa: i32,
    /// One of `RESOLUTIONS`.
    pub resolution: i32,
    /// One of `REFRESH_RATES`.
    pub refresh_rate: i32,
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
        mixed_reality: cfg!(target_os = "android"),
        room_brightness: 100,
        monitor: Monitor::Commodore,
        keyboard: Keyboard::C64,
        location: Location::Room,
        hand_tracking: false,
        spatial_audio: true,
        fine_shadows: true,
        shader: Shader::Auto,
        msaa: 4,
        resolution: 130,
        refresh_rate: 0,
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

    use super::{Keyboard, Location, MSAA, Monitor, REFRESH_RATES, RESOLUTIONS, Settings, Shader};

    const ROOM_BRIGHTNESS: &str = "room_brightness";
    const MONITOR: &str = "monitor";
    const KEYBOARD: &str = "keyboard";
    const LOCATION: &str = "location";
    const SHADER: &str = "shader";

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

    fn fields(s: &mut Settings) -> [(&'static str, &mut bool); 11] {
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
            ("spatial_audio", &mut s.spatial_audio),
            ("fine_shadows", &mut s.fine_shadows),
        ]
    }

    fn numbers(s: &mut Settings) -> [(&'static str, &mut i32, &'static [i32]); 3] {
        [
            ("msaa", &mut s.msaa, &MSAA),
            ("resolution", &mut s.resolution, &RESOLUTIONS),
            ("refresh_rate", &mut s.refresh_rate, &REFRESH_RATES),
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
            let mut get = |key: &str, default: i32| {
                let name = env.new_string(key)?;
                env.call_method(
                    activity,
                    "getSetting",
                    "(Ljava/lang/String;I)I",
                    &[(&name).into(), default.into()],
                )?
                .i()
            };
            settings.room_brightness = get(ROOM_BRIGHTNESS, settings.room_brightness)?;
            let monitor = get(MONITOR, settings.monitor as i32)?;
            if let Some(monitor) = Monitor::ALL.get(monitor as usize) {
                settings.monitor = *monitor;
            }
            let keyboard = get(KEYBOARD, settings.keyboard as i32)?;
            if let Some(keyboard) = Keyboard::ALL.get(keyboard as usize) {
                settings.keyboard = *keyboard;
            }
            let location = get(LOCATION, settings.location as i32)?;
            if let Some(location) = Location::ALL.get(location as usize) {
                settings.location = *location;
            }
            let shader = get(SHADER, settings.shader as i32)?;
            if let Some(shader) = Shader::ALL.get(shader as usize) {
                settings.shader = *shader;
            }
            for (key, value, all) in numbers(&mut settings) {
                let stored = get(key, *value)?;
                if all.contains(&stored) {
                    *value = stored;
                }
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
            let own = numbers(&mut settings).map(|(key, value, _)| (key, *value));
            for (key, value) in own.into_iter().chain([
                (SHADER, settings.shader as i32),
                (ROOM_BRIGHTNESS, settings.room_brightness),
                (MONITOR, settings.monitor as i32),
                (KEYBOARD, settings.keyboard as i32),
                (LOCATION, settings.location as i32),
            ]) {
                let name = env.new_string(key)?;
                env.call_method(
                    activity,
                    "putSetting",
                    "(Ljava/lang/String;I)V",
                    &[(&name).into(), value.into()],
                )?;
            }
            Ok(())
        });
    }
}
