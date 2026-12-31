use super::*;

const QUEST: [f32; 9] = [72.0, 80.0, 90.0, 96.0, 100.0, 120.0, 144.0, 180.0, 200.0];

#[test]
fn the_rate_is_a_multiple_of_the_cores() {
    let pick = |fps| pick_rate(&QUEST, fps);
    assert_eq!(pick(50.12), Some(100.0));
    assert_eq!(pick(59.83), Some(120.0));
    // Nothing fits, but 72 is close.
    assert_eq!(pick(70.086), Some(72.0));
    assert_eq!(pick(71.0), Some(72.0));
    assert_eq!(pick(65.0), Some(120.0));
    assert_eq!(pick_rate(&[72.0, 90.0, 120.0], 50.12), Some(120.0));
    assert_eq!(pick_rate(&[], 50.0), None);
}

/// Display frames between steps, over the display times `times`.
fn steps(times: impl Iterator<Item = i64>, period: i64, fps: f64) -> Vec<usize> {
    let mut pace = Pace::default();
    let frame = Duration::from_secs_f64(1.0 / fps);
    let at: Vec<usize> = times
        .enumerate()
        .filter(|(_, time)| pace.step(*time, period, frame).unwrap())
        .map(|(i, _)| i)
        .collect();
    at.windows(2).map(|w| w[1] - w[0]).collect()
}

#[test]
fn every_second_display_frame_steps_a_c64() {
    // The display's clock is a little off what it says.
    let gaps = steps((0..5000).map(|i| i * 10_004_000), 10_000_000, 50.12);
    assert!(gaps.len() > 2400);
    assert!(gaps.iter().all(|gap| *gap == 2));
}

#[test]
fn a_missed_display_frame_does_not_shift_the_steps() {
    let times = (0..20).filter(|i| *i != 8).map(|i| i * 10_000_000);
    assert_eq!(steps(times, 10_000_000, 50.0), [2, 2, 2, 2, 1, 2, 2, 2, 2]);
}

#[test]
fn a_rate_that_does_not_fit_leaves_it_to_the_clock() {
    let frame = Duration::from_secs_f64(1.0 / 50.0);
    assert_eq!(Pace::default().step(0, 13_888_888, frame), None);
}

/// Whether each display frame is lit, and whether the core steps for it.
fn black_frames(times: &[i64], period: i64, fps: f64) -> Vec<(bool, bool)> {
    let mut pace = Pace::default();
    let frame = Duration::from_secs_f64(1.0 / fps);
    let mut next = |time: &i64| {
        let lit = pace.lit(period, frame, true);
        (lit, pace.step(*time, period, frame).unwrap_or(false))
    };
    times.iter().map(&mut next).collect()
}

#[test]
fn every_other_frame_is_black_whatever_the_clock_does() {
    let ms = 1_000_000;
    // Missed display frames, a stall, and times that jitter and jump back.
    let mut times: Vec<i64> = (0..400)
        .map(|i| i * 10 * ms + (i % 3 - 1) * 4 * ms)
        .collect();
    times.retain(|t| ![7, 30, 31, 90].contains(&(t / (10 * ms))));
    times.iter_mut().skip(100).for_each(|t| *t += 333 * ms);
    times.iter_mut().skip(200).for_each(|t| *t -= 15 * ms);
    for fps in [50.12, 25.0] {
        let frames = black_frames(&times, 10 * ms, fps);
        assert!(frames.windows(2).all(|w| w[0].0 != w[1].0), "{fps}");
        // A new picture is never for a black one.
        assert!(frames.iter().all(|(lit, step)| *lit || !step), "{fps}");
    }
}

#[test]
fn black_frames_leave_the_core_its_speed() {
    let times: Vec<i64> = (0..6000).map(|i| i * 8_333_333).collect();
    for (fps, n) in [(60.0, 2), (30.0, 4)] {
        let frames = black_frames(&times, 8_333_333, fps);
        let steps = frames.iter().filter(|(_, step)| *step).count();
        assert!(steps.abs_diff(6000 / n) <= 2, "{fps}: {steps}");
    }
}

#[test]
fn only_a_matched_rate_has_black_frames() {
    let any_black = |period, fps, wanted| {
        let mut pace = Pace::default();
        let frame = Duration::from_secs_f64(1.0 / fps);
        (0..4).any(|_| !pace.lit(period, frame, wanted))
    };
    assert!(any_black(10_000_000, 50.12, true));
    assert!(!any_black(10_000_000, 50.12, false));
    // DOS, a C64 before the display has changed its rate, and an odd multiple.
    assert!(!any_black(8_333_333, 70.086, true));
    assert!(!any_black(8_333_333, 50.12, true));
    assert!(!any_black(8_333_333, 40.0, true));
    // It fits, but would flicker.
    assert!(!any_black(13_888_888, 36.0, true));
}
