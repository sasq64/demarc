use glam::Quat;

use super::*;

const HEAD_POSE: Pose = Pose::IDENTITY;

/// How loud each ear gets a tone from `at`, with the head at the origin.
fn ears(head: &Pose, at: Vec3) -> (f32, f32) {
    let heard = Heard::new(head, at, 1.0);
    let mut spatial = Spatial::new(44100, Arc::new(Mutex::new([heard; 2]))).unwrap();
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
    assert!((3.5..4.5).contains(&ratio), "{ratio}");
    let close = Heard::new(&HEAD_POSE, Vec3::new(0.0, 0.0, -0.01), 1.0);
    assert_eq!(close.gain, LOUDEST);
}

#[test]
fn any_size_of_buffer_loses_nothing() {
    let heard = Heard::new(&HEAD_POSE, Vec3::new(0.0, 0.0, -FULL), 1.0);
    let mut spatial = Spatial::new(48000, Arc::new(Mutex::new([heard; 2]))).unwrap();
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
