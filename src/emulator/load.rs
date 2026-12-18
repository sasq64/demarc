//! The asynchronous two-phase load of a release into an [`Emulator`].

use std::collections::HashMap;
use std::sync::Arc;

use anyhow::Result;
use bevy::prelude::*;

use super::{EmuState, Emulator, InputMode};
use crate::config::GlobalSettings;
use crate::emu_file::{DOWNLOAD_COUNTER, EmuFile, FileSource, Override, UrlList};
use crate::jobs::{Job, JobError, JobProgress, drop_on_pool};
use crate::newsys::{self, LoadResult, NewSys};
use crate::workfile::WorkFile;

/// The two off-thread halves a load is made of, in the order they run.
enum LoadPhase {
    /// Resolves the download *and* unpacks it — see [`newsys::unpack_release`].
    Unpacking {
        job: Job<WorkFile>,
        over: Option<Override>,
    },
    /// Unpacked, waiting for [`Emulator::choose_entry`].
    Choosing {
        work_file: WorkFile,
        over: Option<Override>,
        entries: Vec<std::path::PathBuf>,
    },
    /// Tears the old core down and builds the new one.
    Creating(Job<LoadResult>),
}

impl LoadPhase {
    fn cancel(&self) {
        match self {
            LoadPhase::Unpacking { job, .. } => job.cancel(),
            LoadPhase::Choosing { .. } => {}
            LoadPhase::Creating(job) => job.cancel(),
        }
    }
}

/// A load started by [`load_async`] whose job hasn't landed yet.
pub(crate) struct PendingLoad {
    /// What the entry is called, kept here because the job reports only a
    /// [`WorkFile`] and the entry itself is gone by the time it lands — and on
    /// failure there is nowhere else left to read the title from.
    file: EmuFile,
    phase: LoadPhase,
    /// Stop after the unpack and ask which file to start.
    pub(crate) choose: bool,
}

/// What [`Emulator::update_load`] found this frame.
pub(crate) enum LoadStatus {
    /// No load in flight.
    Idle,
    /// A download is still running; the previously loaded core, if any, keeps
    /// running meanwhile.
    Pending,
    /// The release is unpacked and these are its files to pick from, see
    /// [`Emulator::choose_entry`].
    Choose(Vec<String>),
    /// The load finished this frame — `result` is `Ok` when the new core is
    /// live.
    ///
    /// `title` names the entry this was for. It is carried here because on
    /// failure there is nowhere else left to read it from:
    /// [`Emulator::work_file`] still describes whatever was loaded before.
    Done { title: String, result: Result<()> },
}

/// Begin loading `emu_file`, downloading it first if it is URL-backed.
///
/// Returns immediately. Downloading and unpacking run on the I/O pool, and so
/// does building the core out of what they produced
/// (`Emulator::start_create`) — the main thread only takes the finished
/// backend over. So the core currently running keeps running (and playing)
/// until the download is in.
///
/// Only the job is started here: cancelling a load already in flight, the
/// download counters and the emulator's own state are the caller's
/// ([`handle_loading`]).
pub fn load_async(
    emu_file: &EmuFile,
    over: Option<&Override>,
    global: &GlobalSettings,
) -> PendingLoad {
    let name = if emu_file.game_info.title.is_empty() {
        "load"
    } else {
        emu_file.game_info.title
    }
    .to_string();

    // Resolution and unpacking both run off-thread; only what touches shared
    // state — system detection, conversion, core creation — is left for
    // `load_prepared` on the main thread. `NewSys` and the `WorkFile` it
    // builds own their meta, so the entry's borrowed pairs are copied into
    // `String`s here, at the one boundary where the file list hands work off.
    let mut meta: HashMap<String, String> = emu_file
        .meta_strings()
        .map(|(k, v)| (k.to_owned(), v.into_owned()))
        .chain(global.0.iter().map(|(k, v)| ((*k).to_owned(), v.clone())))
        .collect();
    if over.is_some_and(|o| o.sfx) {
        meta.insert(newsys::SFX.into(), "true".into());
    }
    let disk_set = over.is_some_and(|o| o.disk_set);
    if disk_set {
        meta.insert(newsys::DISK_SET.into(), "true".into());
    }
    let mut source = emu_file.path.clone();
    // The one part of an override that has to happen before the transfer:
    // where the release comes from, or which of its downloads is the demo.
    if let Some(url) = over.and_then(|o| o.download_url) {
        source = FileSource::Url(UrlList::one(url));
    } else if let Some(name) = over.and_then(|o| o.download) {
        source.pick_download(name);
    }
    let writeback = over.filter(|o| o.cache_writeback).cloned();
    let job = Job::spawn(name, move |progress| {
        let on_progress = |done, total: Option<u64>| {
            progress.set_done(done);
            progress.set_total(total.unwrap_or(0));
        };
        let (path, fetched) = if disk_set {
            source.resolve_disk_set_with_progress(&on_progress)?
        } else {
            source.resolve_with_progress(&on_progress)?
        };
        let mut meta = meta;
        meta.insert("fetched".into(), fetched.join(";"));
        database::csdb_latest::add_page_tags(&mut meta);
        // Unpacking has no useful byte count; flip back to indeterminate so
        // a progress bar doesn't sit at 100% for the rest of the job.
        progress.set_total(0);
        progress.set_done(0);
        match &writeback {
            Some(over) => newsys::unpack_release_writeback(path, &meta, over),
            None => newsys::unpack_release(path, &meta),
        }
    });

    PendingLoad {
        file: emu_file.clone(),
        phase: LoadPhase::Unpacking {
            job,
            over: over.cloned(),
        },
        choose: false,
    }
}

impl Emulator {
    /// Cancel any load in flight and start loading `emu_file`.
    pub(crate) fn start_load(
        &mut self,
        emu_file: &EmuFile,
        over: Option<&Override>,
        global: &GlobalSettings,
    ) {
        if let Some(previous) = &self.pending_load {
            previous.phase.cancel();
            DOWNLOAD_COUNTER.ended();
        }
        self.state = EmuState::Loading;
        self.load_error = None;
        self.failed_file = None;
        self.pending_load = Some(load_async(emu_file, over, global));
        DOWNLOAD_COUNTER.started();
    }

    /// Drive a [`load_async`] forward; call once per frame.
    ///
    /// Both halves of the load run on the job pool: the unpacked [`WorkFile`]
    /// the first one produces is handed straight to a second job that tears the
    /// old core down and builds the new one, and only the finished
    /// [`LoadResult`] is taken over here. The caller sees exactly the outcome
    /// the old synchronous `load` produced — just some frames later.
    pub fn update_load(&mut self, time: &Time, sys: &Arc<NewSys>) -> LoadStatus {
        let Some(pending) = self.pending_load.as_mut() else {
            return LoadStatus::Idle;
        };
        match &mut pending.phase {
            LoadPhase::Unpacking { job, .. } => {
                // `poll` hands the result over exactly once, so it has to be
                // kept here rather than re-read after the `take` below.
                let Some(resolved) = job.poll() else {
                    return LoadStatus::Pending;
                };
                let PendingLoad {
                    file,
                    phase,
                    choose,
                } = self.pending_load.take().expect("checked just above");
                let LoadPhase::Unpacking { over, .. } = phase else {
                    unreachable!("matched just above");
                };
                match resolved {
                    Ok(work_file) => {
                        let entries = if choose {
                            NewSys::loadable_files(&work_file.path).unwrap_or_default()
                        } else {
                            vec![]
                        };
                        if entries.len() < 2 {
                            self.start_create(sys, file, work_file, over);
                            return LoadStatus::Pending;
                        }
                        let names = entries
                            .iter()
                            .map(|e| e.strip_prefix(&work_file.path).unwrap_or(e))
                            .map(|e| e.to_string_lossy().into_owned())
                            .collect();
                        self.pending_load = Some(PendingLoad {
                            file,
                            phase: LoadPhase::Choosing {
                                work_file,
                                over,
                                entries,
                            },
                            choose,
                        });
                        LoadStatus::Choose(names)
                    }
                    Err(err) => {
                        DOWNLOAD_COUNTER.ended();
                        let title = file.game_info.title.to_string();
                        self.failed_file = Some(file);
                        LoadStatus::Done {
                            title,
                            result: Err(Self::job_error(err)),
                        }
                        //self.failed_load(advance, info.title.to_string(), Self::job_error(err))
                    }
                }
            }
            LoadPhase::Choosing { .. } => LoadStatus::Pending,
            LoadPhase::Creating(job) => {
                let Some(resolved) = job.poll() else {
                    return LoadStatus::Pending;
                };
                let PendingLoad { file, .. } =
                    self.pending_load.take().expect("checked just above");
                // Past the `poll` above the load is over one way or another --
                // landed, failed or cancelled -- so it stops counting here,
                // whichever of the branches below the outcome takes.
                DOWNLOAD_COUNTER.ended();
                let title = file.game_info.title.to_string();
                match resolved {
                    Ok(res) => {
                        self.finish_load(time, res, file);
                        LoadStatus::Done {
                            title,
                            result: Ok(()),
                        }
                    }
                    Err(err) => {
                        self.failed_file = Some(file);
                        LoadStatus::Done {
                            title,
                            result: Err(Self::job_error(err)),
                        }
                        //self.failed_load(advance, title, Self::job_error(err)),
                    }
                }
            }
        }
    }

    /// The file a playlist command applies to, and the URLs it was fetched from.
    pub(crate) fn playlist_file(&self) -> Option<(EmuFile, String)> {
        match &self.failed_file {
            Some(file) => Some((file.clone(), String::new())),
            None => self.core.is_some().then(|| {
                (
                    self.emu_file.clone(),
                    self.work_file.get_meta_or("fetched", ""),
                )
            }),
        }
    }

    /// Let go of the running core without blocking the main thread, for
    /// callers that are not about to build another one.
    ///
    /// Unlike [`start_create`](Self::start_create) nothing has to wait for the
    /// teardown to finish, so it is simply detached.
    pub(crate) fn drop_core_async(&mut self) {
        if let Some(core) = self.core.take() {
            drop_on_pool(core);
        }
    }

    /// Unload the running content, leaving the view empty.
    pub(crate) fn stop(&mut self) {
        self.drop_core_async();
        self.frame_queue.clear();
        self.state = EmuState::Stopped;
    }

    pub(crate) fn pending_title(&self) -> String {
        let file = self.pending_load.as_ref().map(|p| &p.file);
        file.map(|f| f.game_info.title.to_owned())
            .unwrap_or_default()
    }

    /// Go on with a load waiting in [`LoadStatus::Choose`], starting its file
    /// `entry`, or the one the systems pick.
    pub(crate) fn choose_entry(&mut self, sys: &Arc<NewSys>, entry: Option<usize>) {
        let Some(PendingLoad {
            file,
            phase:
                LoadPhase::Choosing {
                    mut work_file,
                    over,
                    entries,
                },
            ..
        }) = self
            .pending_load
            .take_if(|p| matches!(p.phase, LoadPhase::Choosing { .. }))
        else {
            return;
        };
        if let Some(path) = entry.and_then(|i| entries.get(i)) {
            work_file.path = path.clone();
        }
        self.start_create(sys, file, work_file, over);
    }

    /// Drop a load waiting in [`LoadStatus::Choose`], leaving what runs alone.
    pub(crate) fn cancel_choice(&mut self) {
        if self
            .pending_load
            .take_if(|p| matches!(p.phase, LoadPhase::Choosing { .. }))
            .is_some()
        {
            DOWNLOAD_COUNTER.ended();
            self.state = if self.core.is_some() {
                EmuState::Running
            } else {
                EmuState::Stopped
            };
        }
    }

    /// Start the second half of a load. From here on this emulator has no core,
    /// and the job pool holds both the old one — to tear down — and everything
    /// needed to build the new one.
    ///
    /// The old core is taken before the new one is built, and let go of by the
    /// job before it starts on it: a backend may own something the machine only
    /// has one of, and the next one cannot take it until this one has let go.
    /// `musix`'s sc68 plugin is the case that bites — libsc68 has a
    /// process-wide init that the plugin claims per song, so a second SNDH
    /// loaded while the first is still alive fails to init and no plugin is
    /// found for the file — but libretro cores are widely non-reentrant in the
    /// same way.
    ///
    /// The cost is that a load which fails leaves nothing running rather than
    /// the previous entry; the frontend already draws that state (it skips an
    /// emulator with no core), and tv mode steps on to the next.
    fn start_create(
        &mut self,
        sys: &Arc<NewSys>,
        file: EmuFile,
        work_file: WorkFile,
        over: Option<Override>,
    ) {
        let old_core = self.core.take();
        let sys = Arc::clone(sys);
        let name = if file.game_info.title.is_empty() {
            "load"
        } else {
            file.game_info.title
        };
        let job = Job::spawn(name, move |_| {
            // Both of these block for long enough to be seen as a dropped frame
            // on the main thread: a core's `retro_deinit` joins its worker
            // thread, and building the next one runs `retro_load_game` — and
            // downloads the core itself when it is not cached yet.
            drop(old_core);
            sys.load_prepared(work_file, over.as_ref())
        });
        self.pending_load = Some(PendingLoad {
            file,
            phase: LoadPhase::Creating(job),
            choose: false,
        });
    }

    /// Unwrap a [`JobError`] into the error the frontend reports.
    ///
    /// `Failed` is unwrapped rather than wrapped: `load_error::classify`
    /// downcasts along the error chain to tell a 404 from a dead mirror, and an
    /// extra layer on top would still work but buys nothing.
    fn job_error(err: JobError) -> anyhow::Error {
        match err {
            JobError::Failed(err) => err,
            JobError::Cancelled => anyhow::anyhow!("load cancelled"),
        }
    }

    /// Report a load that didn't happen, re-arming the advance it consumed.
    ///
    /// Restoring `run_next`/`run_prev` leaves the frontend where the old
    /// synchronous path left it on failure: still asking to move on, so tv mode
    /// steps past the broken entry, while an interactive session clears them
    /// itself and stops on the error message.
    #[allow(dead_code)]
    fn failed_load(
        &mut self,
        advance: (bool, bool),
        title: String,
        err: anyhow::Error,
    ) -> LoadStatus {
        (self.run_next, self.run_prev) = advance;
        LoadStatus::Done {
            title,
            result: Err(err),
        }
    }

    // The pair below is what a real progress bar would be built from. What the
    // UI draws today is only the count of downloads in flight
    // ([`crate::emu_file::downloads_in_progress`]), so outside the tests
    // nothing calls them — but the byte counting behind `load_progress` is
    // plumbed end to end already (`fetch` counts,
    // [`FileSource::resolve_with_progress`] forwards).

    /// True while a [`load_async`] download is outstanding.
    #[cfg(test)]
    pub fn is_loading(&self) -> bool {
        self.pending_load.is_some()
    }

    /// Byte progress of the download in flight. Reports an unknown total for a
    /// multi-disk set and for a server that declares no size.
    #[allow(dead_code)]
    pub fn load_progress(&self) -> Option<&JobProgress> {
        self.pending_load.as_ref().and_then(|p| match &p.phase {
            LoadPhase::Unpacking { job, .. } => Some(job.progress()),
            LoadPhase::Choosing { .. } => None,
            LoadPhase::Creating(job) => Some(job.progress()),
        })
    }

    /// Load `emu_file` here and now, downloading and unpacking it on this
    /// thread. [`load_async`] is what the frontend uses;
    /// this is the whole thing in one call, for a caller with nothing on
    /// screen to keep running — which today is nobody, since the frontend went
    /// asynchronous, but it is the one place the synchronous order of the load
    /// is still written out.
    #[allow(dead_code)]
    pub fn load(
        &mut self,
        time: &Time,
        sys: &NewSys,
        emu_file: &EmuFile,
        over: Option<&Override>,
    ) -> Result<()> {
        let mut source = emu_file.path.clone();
        let path = source.resolve()?;

        // `NewSys` and the `WorkFile` it builds own their meta, so the entry's
        // borrowed pairs are copied into `String`s here, at the one boundary
        // where the file list hands work off.
        let meta: HashMap<String, String> = emu_file
            .meta_strings()
            .map(|(k, v)| (k.to_owned(), v.into_owned()))
            .collect();

        let work_file = newsys::unpack_release(path, &meta)?;
        // Same order the asynchronous path keeps: the old core lets go of
        // whatever it owns before the new one is built (see
        // [`start_create`](Self::start_create)).
        self.core = None;
        let res = sys.load_prepared(work_file, over)?;
        self.finish_load(time, res, emu_file.clone());
        Ok(())
    }

    /// Take over a [`LoadResult`] built by
    /// [`NewSys::load_prepared`](crate::newsys::NewSys::load_prepared) —
    /// everything about starting a release that has to happen on the main
    /// thread, which is only this bookkeeping.
    fn finish_load(&mut self, time: &Time, res: LoadResult, file: EmuFile) {
        self.emu_file = file;
        if res.is_console {
            self.input_mode = InputMode::Joystick1;
        }

        self.is_image = res.system_name.starts_with("Image");
        self.paused = self.is_image && (!self.color_cycle);

        let mut core = res.backend;
        self.self_audio = !self.speed_test && core.set_audio_out(self.sink.out());
        self.core = Some(core);
        self.frame_queue.clear();
        self.conversion = None;
        self.convert_frames = 0;
        self.work_file = res.work_file;

        self.run_next = false;
        self.audio_seen = false;
        self.audio_gap = 0.0;
        self.next_frame = time.elapsed_secs_f64();
        self.start_time = time.elapsed_secs_f64();
        self.last_active_time = time.elapsed_secs();
        trace!("FRAME START");
    }
}

#[cfg(test)]
#[path = "tests/load_tests.rs"]
mod tests;
