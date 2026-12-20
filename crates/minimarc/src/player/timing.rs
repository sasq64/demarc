use super::*;

/// Sink fill, in samples, the drift control steers between. Under the lower
/// one the core runs ahead rather than let the ring run dry.
pub(super) const AUDIO_BUF: (usize, usize) = (3000, 18000);

/// How long the picture is held back, to meet the sound from a speaker.
#[cfg(not(all(target_os = "android", feature = "quest")))]
pub(super) const VIDEO_DELAY: Duration = Duration::from_millis(240);
/// The ring's usual fill and the speaker, less the 40 ms until a frame is seen.
#[cfg(all(target_os = "android", feature = "quest"))]
pub(super) const VIDEO_DELAY: Duration = Duration::from_millis(100);
/// The frames of `VIDEO_DELAY` the core's thread may run ahead, its slack for
/// frames that take too long.
pub(super) const QUEUE: usize = 4;

/// Frames per frame of delay added back once there is no input to show.
pub(super) const DELAY_RAMP: usize = 5;

/// The output latency `VIDEO_DELAY` was tuned with: the phone's speaker.
#[cfg(not(all(target_os = "android", feature = "quest")))]
pub(super) const SPEAKER_LATENCY: Duration = Duration::from_millis(220);
/// The headset's.
#[cfg(all(target_os = "android", feature = "quest"))]
pub(super) const SPEAKER_LATENCY: Duration = Duration::from_millis(25);
pub(super) const MAX_EXTRA_DELAY: Duration = Duration::from_secs(1);

/// The video delay in frames of `frame_time`, with the output this late.
pub(super) fn delay_frames(frame_time: Duration, latency: Duration) -> usize {
    let extra = latency.saturating_sub(SPEAKER_LATENCY).min(MAX_EXTRA_DELAY);
    ((VIDEO_DELAY + extra).as_secs_f64() / frame_time.as_secs_f64()).round() as usize
}

/// How many frames are usually `queued` when one is taken: a slow core leaves
/// fewer than it may. Stays at `waiting` until the average is clear of it.
pub(super) fn settle(waiting: usize, avg: &mut f64, queued: usize) -> usize {
    *avg = *avg * 0.98 + queued as f64 * 0.02;
    if (*avg - waiting as f64).abs() > 0.75 {
        avg.round() as usize
    } else {
        waiting
    }
}

#[derive(Default)]
pub(super) struct Stat {
    pub(super) sum: Duration,
    pub(super) max: Duration,
    pub(super) n: u32,
}

impl Stat {
    pub(super) fn add(&mut self, d: Duration) {
        self.sum += d;
        self.max = self.max.max(d);
        self.n += 1;
    }
}

impl std::fmt::Display for Stat {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let ms = |d: Duration| d.as_secs_f64() * 1000.0;
        let avg = ms(self.sum) / self.n.max(1) as f64;
        write!(f, "{avg:.1}/{:.1}ms", ms(self.max))
    }
}

/// Timings logged every few seconds when `MINIMARC_PERF` is set.
#[derive(Default)]
pub(super) struct Perf {
    pub(super) latency: Duration,
    pub(super) since: Option<Instant>,
    pub(super) last_tick: Option<Instant>,
    pub(super) ticks: u32,
    pub(super) gap_max: Duration,
    /// `frames_stepped` at `since`.
    pub(super) stepped: u64,
    pub(super) ui: Stat,
    pub(super) render: Stat,
    pub(super) audio_min: Option<usize>,
    /// Steps that did not show the frame after the last.
    pub(super) uneven: u32,
}

impl Perf {
    pub(super) fn tick(&mut self, stepped: u64, cpu: f32) {
        let now = Instant::now();
        if let Some(last) = self.last_tick {
            self.gap_max = self.gap_max.max(now - last);
        }
        self.last_tick = Some(now);
        self.ticks += 1;
        let since = *self.since.get_or_insert(now);
        let secs = (now - since).as_secs_f64();
        if secs >= 5.0 {
            let per_sec = |n: u32| n as f64 / secs;
            info!(
                "perf: ticks {:.1}/s, core {:.1}/s {:.0}%, draws {:.1}/s ui {} render {}, \
                 max gap {:.1}ms, uneven {}, audio min {:?}, latency {:?}",
                per_sec(self.ticks),
                stepped.saturating_sub(self.stepped) as f64 / secs,
                cpu * 100.0,
                per_sec(self.render.n),
                self.ui,
                self.render,
                self.gap_max.as_secs_f64() * 1000.0,
                self.uneven,
                self.audio_min,
                self.latency
            );
            *self = Perf {
                since: Some(now),
                stepped,
                last_tick: Some(now),
                ..Default::default()
            };
        }
    }
}
