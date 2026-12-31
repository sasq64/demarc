use glam::Quat;

use super::*;

const HEAD_POSE: Pose = Pose::IDENTITY;

/// How loud each ear gets a tone from `at`, with the head at the origin.
fn ears(head: &Pose, at: Vec3) -> (f32, f32) {
    let heard = Heard::new(head, at, 1.0);
    let mut spatial = Spatial::new(44100, Arc::new(Mutex::new(Scene::new([heard; 2], false)))).unwrap();
    let mut energy = (0.0, 0.0);
    let mut phase = 0.0f32;
    for _ in 0..8 {
        let mut output = vec![0.0; BLOCK * 2];
        for frame in output.as_chunks_mut::<2>().0 {
            phase += 2000.0 * std::f32::consts::TAU / 44100.0;
            frame[0] = phase.sin() * 0.25;
        }
        spatial.run(&mut output);
        for frame in output.as_chunks::<2>().0 {
            energy.0 += frame[0] * frame[0];
            energy.1 += frame[1] * frame[1];
        }
    }
    energy
}

#[test]
fn a_speaker_is_heard_on_its_side() {
    let (left, right) = ears(&HEAD_POSE, Vec3::new(1.0, 0.0, -0.3));
    assert!(right > left * 4.0, "{left} {right}");
    let (left, right) = ears(&HEAD_POSE, Vec3::new(-1.0, 0.0, -0.3));
    assert!(left > right * 4.0, "{left} {right}");
}

#[test]
fn turning_the_head_moves_it() {
    // Looking to the left, what was ahead is on the right.
    let head = Pose {
        rotation: Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
        ..Pose::IDENTITY
    };
    let (left, right) = ears(&head, Vec3::new(0.0, 0.0, -1.0));
    assert!(right > left * 4.0, "{left} {right}");
}

#[test]
fn further_off_is_fainter() {
    let near = ears(&HEAD_POSE, Vec3::new(0.0, 0.0, -FULL));
    let far = ears(&HEAD_POSE, Vec3::new(0.0, 0.0, -FULL * 2.0));
    let ratio = near.0 / far.0;
    assert!((1.8..2.2).contains(&ratio), "{ratio}");
    let close = Heard::new(&HEAD_POSE, Vec3::new(0.0, 0.0, -0.01), 1.0);
    assert_eq!(close.gain, LOUDEST);
}

#[test]
fn any_size_of_buffer_loses_nothing() {
    let heard = Heard::new(&HEAD_POSE, Vec3::new(0.0, 0.0, -FULL), 1.0);
    let mut spatial = Spatial::new(48000, Arc::new(Mutex::new(Scene::new([heard; 2], false)))).unwrap();
    let mut sizes = [100, 700, 512, 3, 1024].into_iter().cycle();
    let mut heard = 0.0;
    for _ in 0..40 {
        let mut output = vec![0.5; sizes.next().unwrap() * 2];
        spatial.run(&mut output);
        assert!(output.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
        heard += output.iter().map(|s| s.abs()).sum::<f32>();
    }
    assert!(heard > 0.0);
    assert!(spatial.ready.len() <= BLOCK * 2);
    assert!(spatial.input[0].len() < BLOCK);
}

/// How loud the hall and the direct sound are, and the loudest sample of both.
#[test]
fn the_hall_is_behind_the_music() {
    let heard = Heard { towards: Vec3::NEG_Z, gain: 1.8 };
    let run = |scene: Scene| {
        let mut spatial = Spatial::new(44100, Arc::new(Mutex::new(scene))).unwrap();
        let mut seed = 1u32;
        let mut output = vec![0.0; 44100 * 2 * 2];
        // Noise with less of the high notes, as music is.
        let mut last = [0.0; 2];
        for frame in output.as_chunks_mut::<2>().0 {
            for (sample, last) in frame.iter_mut().zip(&mut last) {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                *last += (seed as f32 / u32::MAX as f32 * 2.0 - 1.0 - *last) * 0.2;
                // Quiet enough for the limiter to leave it alone.
                *sample = *last * 0.5;
            }
        }
        output.chunks_mut(BLOCK * 2).for_each(|part| spatial.run(part));
        output.split_off(44100 * 2)
    };
    let hall = Scene::new([heard; 2], true);
    let both = run(hall);
    let direct = run(Scene { hall: false, ..hall });
    let energy = |samples: &mut dyn Iterator<Item = f32>| samples.map(|s| s * s).sum::<f32>();
    let wet = energy(&mut both.iter().zip(&direct).map(|(b, d)| b - d));
    let level = 10.0 * (wet / energy(&mut direct.iter().copied())).log10();
    let peak = both.iter().fold(0.0f32, |peak, s| peak.max(s.abs()));
    println!("{level} dB, peak {peak}");
    assert!((-8.0..-4.0).contains(&level), "{level}");
    assert!(peak < 1.0, "{peak}");
}

#[test]
fn a_peak_turns_both_ears_down_for_a_while() {
    let mut limiter = Limiter::new(44100);
    assert_eq!(limiter.run((0.9, -0.5)), [0.9, -0.5]);
    assert_eq!(limiter.run((2.0, -1.0)), [1.0, -0.5]);
    let after = limiter.run((0.5, 0.5))[0];
    assert!((0.25..0.26).contains(&after), "{after}");
    (0..44100 * 2).for_each(|_| _ = limiter.run((0.0, 0.0)));
    assert!(limiter.run((0.5, 0.5))[0] > 0.499);
}
