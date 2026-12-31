//! Keeping the core in step with the headset's display.

use std::time::Duration;

/// How far off a whole number of display frames a core's frame may be: the
/// audio's drift control hides it, and has some of its 1% left.
const SLACK: f64 = 0.006;

/// At 144 Hz the GPU falls behind when the picture is close.
const MAX_RATE: f32 = 120.0;

/// Black frames flicker on a display slower than about 100 Hz.
const MAX_BLACK_PERIOD: i64 = 10_500_000;

/// Display frames for each of the core's, if it is close to a whole number.
fn multiple(frame: f64, period: f64) -> Option<i64> {
    let n = (frame / period).round();
    (n >= 1.0 && (frame / (n * period) - 1.0).abs() <= SLACK).then_some(n as i64)
}

/// How much faster than the core a display may be for a frame shown twice now
/// and then to be better than an uneven pattern at the fastest rate.
const NEAR: f64 = 0.04;

/// The refresh rate to show `fps` at: the fastest that is a multiple of it,
/// else one just above it, else the fastest.
pub(super) fn pick_rate(rates: &[f32], fps: f64) -> Option<f32> {
    let fits = |rate: &f32| multiple(1.0 / fps, 1.0 / *rate as f64).is_some();
    let fastest = |a: &f32, b: &f32| a.total_cmp(b);
    let rates = rates.iter().copied().filter(|rate| *rate <= MAX_RATE);
    let exact = rates.clone().filter(fits).max_by(fastest);
    let near = |rate: &f32| (1.0..1.0 + NEAR).contains(&(*rate as f64 / fps));
    exact
        .or_else(|| rates.clone().find(near))
        .or_else(|| rates.max_by(fastest))
}

/// Steps the core every so many display frames. Times are in nanoseconds.
#[derive(Default)]
pub(super) struct Pace {
    due: Option<i64>,
    /// Every other display frame is black.
    black: bool,
    /// The last display frame was a black one.
    was_black: bool,
}

impl Pace {
    /// Whether the next display frame has the picture, with `black` frames
    /// wanted. Call it once for each, before `step`: they alternate whatever
    /// the clock does. None are black unless each of the core's frames gets
    /// as many black ones as lit.
    pub(super) fn lit(&mut self, period: i64, frame_time: Duration, black: bool) -> bool {
        let n = multiple(frame_time.as_nanos() as f64, period as f64);
        let matched = n.is_some_and(|n| n % 2 == 0);
        self.black = black && matched && period <= MAX_BLACK_PERIOD;
        self.was_black = self.black && !self.was_black;
        !self.was_black
    }

    /// Whether to step the core for the display frame at `time`. None when the
    /// display does not fit it, and the clock has to do.
    pub(super) fn step(&mut self, time: i64, period: i64, frame_time: Duration) -> Option<bool> {
        let Some(n) = multiple(frame_time.as_nanos() as f64, period as f64) else {
            self.due = None;
            return None;
        };
        let due = self.due.unwrap_or(time);
        // A leftover from another rate, or from before a pause.
        let due = if (time - due).abs() > 2 * n * period {
            time
        } else {
            due
        };
        self.due = Some(due);
        // With black frames a new picture waits for a lit one.
        let early = if self.black { period } else { period / 2 };
        if self.was_black || time + early < due {
            return Some(false);
        }
        // The next counts from the display's own time, unless this one is off.
        let off = (time - due).abs() > period / 2;
        let next = if off { due } else { time } + n * period;
        self.due = Some(next.max(time + period));
        Some(true)
    }
}

#[cfg(test)]
#[path = "../../tests/pace_tests.rs"]
mod tests;
