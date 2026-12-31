use super::*;

const RATE: usize = 44100;

/// What the hall makes of a click on the left.
fn answer(reverb: &mut Reverb, seconds: f32) -> Vec<(f32, f32)> {
    let mut input = vec![0.0; (RATE as f32 * seconds) as usize];
    input[0] = 1.0;
    let silence = vec![0.0; input.len()];
    let mut output = vec![(0.0, 0.0); input.len()];
    reverb.run(true, [&input, &silence], &mut output);
    output
}

/// One that has faded in.
fn hall() -> Reverb {
    let mut reverb = Reverb::new(RATE as u32);
    let silence = vec![0.0; RATE / 10];
    reverb.run(true, [&silence, &silence], &mut vec![(0.0, 0.0); RATE / 10]);
    reverb
}

fn energy(output: &[(f32, f32)]) -> f32 {
    output.iter().map(|(l, r)| l * l + r * r).sum()
}

#[test]
fn the_tail_fades_as_in_a_hall() {
    let output = answer(&mut hall(), 4.0);
    assert!(output.iter().all(|(l, r)| l.is_finite() && r.is_finite()));
    let parts: Vec<f32> = output[RATE / 5..].chunks_exact(RATE / 5).map(energy).collect();
    assert!(parts.is_sorted_by(|a, b| a > b), "{parts:?}");
    // From 0.4 s to 1.4 s.
    let fade = 60.0 / (10.0 * (parts[1] / parts[6]).log10());
    assert!((1.0..2.4).contains(&fade), "{fade}");
}

#[test]
fn it_answers_late_and_in_both_ears() {
    let output = answer(&mut hall(), 1.0);
    assert_eq!(energy(&output[..RATE * 27 / 1000]), 0.0);
    // The echoes are much the same in both, the tail is not.
    let tail = &output[RATE / 5..];
    println!("echoes {} tail {}", energy(&output) - energy(tail), energy(tail));
    let (left, right) = tail.iter().fold((0.0, 0.0), |e, (l, r)| (e.0 + l * l, e.1 + r * r));
    assert!((0.5..2.0).contains(&(left / right)), "{left} {right}");
    let both: f32 = tail.iter().map(|(l, r)| l * r).sum();
    assert!(both.abs() < 0.5 * (left * right).sqrt(), "{both}");
}

#[test]
fn it_ends_with_the_hall() {
    let mut reverb = hall();
    answer(&mut reverb, 0.2);
    let silence = vec![0.0; RATE / 10];
    let mut run = |on| {
        let mut output = vec![(0.0, 0.0); silence.len()];
        reverb.run(on, [&silence, &silence], &mut output);
        energy(&output)
    };
    assert!(run(false) > 0.0);
    assert_eq!(run(false), 0.0);
    assert_eq!(run(true), 0.0);
}
