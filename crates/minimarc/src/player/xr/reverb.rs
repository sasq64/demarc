//! How the party's hall answers the sound: a few echoes, then a feedback delay
//! network for the tail. Sizes are those of `models/party/plan.py`.

use std::f32::consts::TAU;

/// Echoes of the ceiling, the two side walls and the back wall: ms after the direct
/// sound, and how loud in each ear.
const ECHOES: [(f32, [f32; 2]); 4] = [
    (28.0, [0.1, 0.1]),
    (71.0, [0.1, 0.035]),
    (76.0, [0.035, 0.1]),
    (130.0, [0.07, 0.07]),
];
/// ms. The shortest is when the tail starts.
const LINES: [f32; 8] = [41.3, 47.9, 53.3, 59.9, 67.1, 73.7, 79.3, 89.9];
/// ms, for each channel on its way in: they make one click many.
const DIFFUSERS: [[f32; 2]; 2] = [[7.1, 11.9], [7.9, 11.3]];
const DIFFUSION: f32 = 0.6;
/// Seconds to fade by 60 dB: the low notes, and those at `HIGH` Hz.
const FADE: f32 = 2.2;
const FADE_HIGH: f32 = 1.0;
const HIGH: f32 = 4000.0;
/// Hz. Less of what is lower goes in.
const LOW_CUT: f32 = 120.0;
const TAIL: f32 = 0.135;
/// Seconds to come and go in.
const SWITCH: f32 = 0.05;

struct Delay {
    samples: Vec<f32>,
    at: usize,
}

impl Delay {
    fn new(ms: f32, rate: f32) -> Self {
        let length = (ms * rate / 1000.0).round().max(1.0) as usize;
        Self { samples: vec![0.0; length], at: 0 }
    }

    /// The oldest sample, whose place `write` takes.
    fn read(&self) -> f32 {
        self.samples[self.at]
    }

    fn write(&mut self, sample: f32) {
        // Denormals are slow.
        self.samples[self.at] = if sample.abs() < 1e-15 { 0.0 } else { sample };
        self.at = (self.at + 1) % self.samples.len();
    }

    /// Delays all frequencies alike in level, each by a time of its own.
    fn diffuse(&mut self, input: f32) -> f32 {
        let old = self.read();
        let new = input + old * DIFFUSION;
        self.write(new);
        old - new * DIFFUSION
    }
}

struct Line {
    delay: Delay,
    gain: f32,
    /// Of the low-pass filter, and what it last gave.
    pole: f32,
    last: f32,
}

impl Line {
    fn new(ms: f32, rate: f32) -> Self {
        let gain = |fade: f32| 10f32.powf(-3.0 * ms / 1000.0 / fade);
        // The one-pole filter that is `ratio` as loud at `HIGH` as at 0 Hz.
        let ratio = (gain(FADE_HIGH) / gain(FADE)).powi(2);
        let (a, b) = (1.0 - ratio, 1.0 - ratio * (TAU * HIGH / rate).cos());
        Self {
            delay: Delay::new(ms, rate),
            gain: gain(FADE),
            pole: (b - (b * b - a * a).sqrt()) / a,
            last: 0.0,
        }
    }

    fn read(&mut self) -> f32 {
        let input = self.delay.read() * self.gain;
        self.last = input + (self.last - input) * self.pole;
        self.last
    }
}

pub(super) struct Reverb {
    echoes: [Delay; ECHOES.len()],
    diffusers: [[Delay; 2]; 2],
    lines: [Line; 8],
    low: [f32; 2],
    low_cut: f32,
    level: f32,
    step: f32,
}

impl Reverb {
    pub(super) fn new(rate: u32) -> Self {
        let rate = rate as f32;
        Self {
            echoes: ECHOES.map(|(ms, _)| Delay::new(ms, rate)),
            diffusers: DIFFUSERS.map(|pair| pair.map(|ms| Delay::new(ms, rate))),
            lines: LINES.map(|ms| Line::new(ms, rate)),
            low: [0.0; 2],
            low_cut: 1.0 - (-TAU * LOW_CUT / rate).exp(),
            level: 0.0,
            step: 1.0 / (SWITCH * rate),
        }
    }

    fn clear(&mut self) {
        let delays = self.echoes.iter_mut().chain(self.diffusers.iter_mut().flatten());
        for delay in delays.chain(self.lines.iter_mut().map(|line| &mut line.delay)) {
            delay.samples.fill(0.0);
        }
        for line in &mut self.lines {
            line.last = 0.0;
        }
        self.low = [0.0; 2];
    }

    /// Adds the hall's answer to `input`, the two channels, to `output`.
    pub(super) fn run(&mut self, on: bool, input: [&[f32]; 2], output: &mut [(f32, f32)]) {
        if !on && self.level == 0.0 {
            return;
        }
        let step = if on { self.step } else { -self.step };
        for ((&left, &right), out) in input[0].iter().zip(input[1]).zip(output) {
            self.level = (self.level + step).clamp(0.0, 1.0);
            let wet = self.frame([left, right]);
            out.0 += wet[0] * self.level;
            out.1 += wet[1] * self.level;
        }
        if self.level == 0.0 {
            self.clear();
        }
    }

    fn frame(&mut self, mut input: [f32; 2]) -> [f32; 2] {
        for (sample, low) in input.iter_mut().zip(&mut self.low) {
            *low += (*sample - *low) * self.low_cut;
            *sample -= *low;
        }
        let mut out = [0.0; 2];
        for (delay, (_, ears)) in self.echoes.iter_mut().zip(ECHOES) {
            let echo = delay.read();
            delay.write((input[0] + input[1]) * 0.5);
            out[0] += echo * ears[0];
            out[1] += echo * ears[1];
        }
        for (sample, pair) in input.iter_mut().zip(&mut self.diffusers) {
            for diffuser in pair {
                *sample = diffuser.diffuse(*sample);
            }
        }
        let mut lines = [0.0; 8];
        for (value, line) in lines.iter_mut().zip(&mut self.lines) {
            *value = line.read();
        }
        for (i, value) in lines.iter().enumerate() {
            out[i % 2] += value * if i % 4 < 2 { TAIL } else { -TAIL };
        }
        mix(&mut lines);
        for (i, (value, line)) in lines.iter().zip(&mut self.lines).enumerate() {
            line.delay.write(value + input[i % 2]);
        }
        out
    }
}

/// A Hadamard matrix: each line into all, with no more or less energy.
fn mix(lines: &mut [f32; 8]) {
    for half in [1, 2, 4] {
        for i in (0..8).filter(|i| i & half == 0) {
            let (a, b) = (lines[i], lines[i + half]);
            (lines[i], lines[i + half]) = (a + b, a - b);
        }
    }
    for value in lines {
        *value *= std::f32::consts::FRAC_1_SQRT_2 / 2.0;
    }
}

#[cfg(test)]
#[path = "../../tests/reverb_tests.rs"]
mod tests;
