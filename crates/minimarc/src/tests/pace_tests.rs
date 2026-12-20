use super::*;

const QUEST: [f32; 9] = [72.0, 80.0, 90.0, 96.0, 100.0, 120.0, 144.0, 180.0, 200.0];

#[test]
fn the_rate_is_a_multiple_of_the_cores() {
    let pick = |fps| pick_rate(&QUEST, fps);
    assert_eq!(pick(50.12), Some(100.0));
    assert_eq!(pick(59.83), Some(120.0));
    // Nothing fits.
    assert_eq!(pick(70.086), Some(120.0));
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
