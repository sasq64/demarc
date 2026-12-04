//! A release's web page, shown by `WebActivity` on Android.

use std::sync::Mutex;

use database::emu_file::EmuFile;

static DBS: Mutex<Vec<(String, &'static [EmuFile])>> = Mutex::new(Vec::new());
static PENDING: Mutex<Option<Request>> = Mutex::new(None);

/// What a button on the page asked for.
pub enum Request {
    Open(Vec<String>),
    Run(EmuFile),
}

pub fn set_dbs(dbs: Vec<(String, &'static [EmuFile])>) {
    *DBS.lock().unwrap() = dbs;
}

/// The picker path for a page of `kind` ("event" or "group") named
/// `name`, if the db has releases there.
fn path_in(kind: &str, name: &str, files: &[EmuFile]) -> Option<Vec<String>> {
    let found = match kind {
        "event" => files.iter().any(|f| f.get_party() == name),
        "group" => files
            .iter()
            .any(|f| f.get_meta("author").split(" & ").any(|a| a == name)),
        _ => false,
    };
    let root = if kind == "event" {
        "Parties"
    } else {
        "Authors"
    };
    found.then(|| vec![root.to_owned(), name.to_owned()])
}

/// Dbs whose pages are on `host` come first, so a Demozoo page opens Demozoo's
/// releases rather than CSDb's.
fn path(kind: &str, name: &str, host: &str) -> Option<Vec<String>> {
    let dbs = DBS.lock().unwrap();
    let (mut ordered, rest): (Vec<_>, Vec<_>) = dbs.iter().partition(|(_, f)| on_host(f, host));
    ordered.extend(rest);
    ordered.into_iter().find_map(|(db, files)| {
        let mut path = path_in(kind, name, files)?;
        path.insert(0, db.clone());
        Some(path)
    })
}

fn on_host(files: &[EmuFile], host: &str) -> bool {
    files
        .first()
        .is_some_and(|f| url_host(f.get_meta("release_url")) == Some(host))
}

/// The release with `id` in the db whose pages are on `host`.
fn release(id: &str, host: &str) -> Option<EmuFile> {
    let dbs = DBS.lock().unwrap();
    dbs.iter()
        .filter(|(_, files)| on_host(files, host))
        .find_map(|(_, files)| release_in(id, files))
}

fn release_in(id: &str, files: &[EmuFile]) -> Option<EmuFile> {
    if id.is_empty() {
        return None;
    }
    files.iter().find(|f| f.get_meta("id") == id).cloned()
}

fn url_host(url: &str) -> Option<&str> {
    url.split_once("://")?.1.split(['/', '?']).next()
}

/// Open the page `template` (a db's `release_url`) gives for release `id`.
pub fn open_release(template: &str, id: &str, css: &str) {
    if !template.is_empty() {
        open(&template.replace("{id}", id), css);
    }
}

pub fn take() -> Option<Request> {
    PENDING.lock().unwrap().take()
}

#[cfg(target_os = "android")]
mod android {
    use std::sync::OnceLock;

    use jni::JNIEnv;
    use jni::JavaVM;
    use jni::objects::{JClass, JObject, JString};
    use jni::sys::jboolean;
    use winit::platform::android::activity::AndroidApp;

    static APP: OnceLock<AndroidApp> = OnceLock::new();

    pub fn set_app(app: AndroidApp) {
        let _ = APP.set(app);
    }

    pub fn app() -> Option<&'static AndroidApp> {
        APP.get()
    }

    /// `MiniActivity.openWeb(url, css)`; `css` names an APK asset.
    pub fn open(url: &str, css: &str) {
        let Some(app) = APP.get() else {
            return;
        };
        let result = (|| -> jni::errors::Result<()> {
            // SAFETY: both pointers stay valid for as long as the activity.
            let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast())? };
            let activity = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
            let mut env = vm.attach_current_thread()?;
            let url = env.new_string(url)?;
            let css = env.new_string(css)?;
            let call = env.call_method(
                &activity,
                "openWeb",
                "(Ljava/lang/String;Ljava/lang/String;)V",
                &[(&url).into(), (&css).into()],
            );
            if call.is_err() {
                let _ = env.exception_clear();
            }
            call.map(|_| ())
        })();
        if let Err(e) = result {
            tracing::warn!("Can't open {url}: {e}");
        }
    }

    /// `MiniActivity.quit()`.
    pub fn quit() {
        let Some(app) = APP.get() else {
            return;
        };
        let result = (|| -> jni::errors::Result<()> {
            // SAFETY: as in `open`.
            let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast())? };
            let activity = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
            let mut env = vm.attach_current_thread()?;
            let call = env.call_method(&activity, "quit", "()V", &[]);
            if call.is_err() {
                let _ = env.exception_clear();
            }
            call.map(|_| ())
        })();
        if let Err(e) = result {
            tracing::warn!("Can't finish the activity: {e}");
        }
    }

    fn page_path(
        env: &mut JNIEnv,
        kind: &JString,
        name: &JString,
        host: &JString,
    ) -> Option<Vec<String>> {
        let kind: String = env.get_string(kind).ok()?.into();
        let name: String = env.get_string(name).ok()?.into();
        let host: String = env.get_string(host).ok()?.into();
        super::path(&kind, &name, &host)
    }

    /// `WebActivity.nativeHasPath(kind, name, host)`.
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_demarc_c64_WebActivity_nativeHasPath(
        mut env: JNIEnv,
        _class: JClass,
        kind: JString,
        name: JString,
        host: JString,
    ) -> jboolean {
        page_path(&mut env, &kind, &name, &host).is_some() as jboolean
    }

    /// `WebActivity.nativeOpenPath(kind, name, host)`.
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_demarc_c64_WebActivity_nativeOpenPath(
        mut env: JNIEnv,
        _class: JClass,
        kind: JString,
        name: JString,
        host: JString,
    ) {
        if let Some(path) = page_path(&mut env, &kind, &name, &host) {
            *super::PENDING.lock().unwrap() = Some(super::Request::Open(path));
        }
    }

    fn page_release(env: &mut JNIEnv, id: &JString, host: &JString) -> Option<super::EmuFile> {
        let id: String = env.get_string(id).ok()?.into();
        let host: String = env.get_string(host).ok()?.into();
        super::release(&id, &host)
    }

    /// `WebActivity.nativeHasRelease(id, host)`.
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_demarc_c64_WebActivity_nativeHasRelease(
        mut env: JNIEnv,
        _class: JClass,
        id: JString,
        host: JString,
    ) -> jboolean {
        page_release(&mut env, &id, &host).is_some() as jboolean
    }

    /// `WebActivity.nativeRun(id, host)`.
    #[unsafe(no_mangle)]
    pub extern "system" fn Java_com_demarc_c64_WebActivity_nativeRun(
        mut env: JNIEnv,
        _class: JClass,
        id: JString,
        host: JString,
    ) {
        if let Some(file) = page_release(&mut env, &id, &host) {
            *super::PENDING.lock().unwrap() = Some(super::Request::Run(file));
        }
    }
}

#[cfg(target_os = "android")]
pub use android::{app, open, quit, set_app};

#[cfg(not(target_os = "android"))]
pub fn open(_url: &str, _css: &str) {}

#[cfg(test)]
#[path = "tests/web_tests.rs"]
mod tests;
