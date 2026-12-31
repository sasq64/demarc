use super::*;

/// Sink fill, in samples, the drift control steers between. Under the lower
/// one the core runs ahead rather than let the ring run dry.
pub const AUDIO_BUF: (usize, usize) = (3000, 18000);

/// How long the picture is held back, to meet the sound.
#[derive(Clone, Copy)]
pub struct Delays {
    pub video: Duration,
    /// The output latency that is tuned for.
    pub latency: Duration,
}

impl Delays {
    /// For a phone's speaker.
    pub const PHONE: Self = Self {
        video: Duration::from_millis(240),
        latency: Duration::from_millis(220),
    };

    /// In frames of `frame_time`, with the output this late.
    pub fn frames(&self, frame_time: Duration, latency: Duration) -> usize {
        let extra = latency.saturating_sub(self.latency).min(MAX_EXTRA_DELAY);
        ((self.video + extra).as_secs_f64() / frame_time.as_secs_f64()).round() as usize
    }
}

/// The frames of `Delays::video` the core's thread may run ahead, its slack for
/// frames that take too long.
pub const QUEUE: usize = 4;

/// Frames per frame of delay added back once there is no input to show.
pub const DELAY_RAMP: usize = 5;

pub const MAX_EXTRA_DELAY: Duration = Duration::from_secs(1);

/// How many frames are usually `queued` when one is taken: a slow core leaves
/// fewer than it may. Stays at `waiting` until the average is clear of it.
pub fn settle(waiting: usize, avg: &mut f64, queued: usize) -> usize {
    *avg = *avg * 0.98 + queued as f64 * 0.02;
    if (*avg - waiting as f64).abs() > 0.75 {
        avg.round() as usize
    } else {
        waiting
    }
}

#[derive(Default)]
pub struct Stat {
    pub sum: Duration,
    pub max: Duration,
    pub n: u32,
}

impl Stat {
    pub fn add(&mut self, d: Duration) {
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
pub struct Perf {
    pub latency: Duration,
    pub since: Option<Instant>,
    pub last_tick: Option<Instant>,
    pub ticks: u32,
    pub gap_max: Duration,
    /// `frames_stepped` at `since`.
    pub stepped: u64,
    pub ui: Stat,
    pub render: Stat,
    pub audio_min: Option<usize>,
    /// Steps that did not show the frame after the last.
    pub uneven: u32,
}

impl Perf {
    pub fn tick(&mut self, stepped: u64, cpu: f32) {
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
