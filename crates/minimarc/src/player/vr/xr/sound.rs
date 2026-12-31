//! The sound comes out of the monitor's two speakers: each is heard from
//! where it is, by a measured head (HRTF), and fainter from further off.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use glam::Vec3;
use hrtf::{HrirSphere, HrtfContext, HrtfProcessor};
use retro_core::audio::AudioSink;

use super::Pose;
use super::reverb::Reverb;

/// Listener 1002 of IRCAM's Listen database, as `hrtf` wants it.
static HEAD: &[u8] = include_bytes!("../../../../models/IRC_1002_C.bin");

/// The left one, from the middle of the screen; the right one mirrors it.
const SPEAKER: Vec3 = Vec3::new(-0.16, -0.02, 0.0);
/// How far off it is as loud as without all this.
const FULL: f32 = 0.8;
/// How many times louder it gets up close.
const LOUDEST: f32 = 2.0;
/// How fast it fades past `FULL`: 1 is as in the open air, 6 dB for twice as far.
const FADE: f32 = 0.5;
/// How much of that is left in the hall, for its reverb to have room.
const IN_HALL: f32 = 0.8;
/// Seconds to get back up after a peak that was too loud.
const RELEASE: f32 = 0.2;
/// Frames worked on at a time: what Android's callback asks for.
const BLOCK: usize = 512;

/// Where a speaker is heard from, as the head sees it, and how loud.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Heard {
    towards: Vec3,
    gain: f32,
}

impl Heard {
    /// `size` is how many times its size the monitor is: as much further off it is as loud.
    pub(super) fn new(head: &Pose, speaker: Vec3, size: f32) -> Self {
        let from = head.rotation.inverse() * (speaker - head.position);
        let near = FULL * size / from.length().max(1e-3);
        Self {
            towards: from.try_normalize().unwrap_or(Vec3::NEG_Z),
            gain: if near < 1.0 { near.powf(FADE) } else { near.min(LOUDEST) },
        }
    }

    fn vector(&self) -> hrtf::Vec3 {
        hrtf::Vec3::new(self.towards.x, self.towards.y, self.towards.z)
    }
}

/// The two speakers, for a monitor whose screen has its middle at `screen`.
pub(super) fn speakers(head: &Pose, monitor: &Pose, screen: Vec3) -> [Heard; 2] {
    let mirrored = Vec3::new(-SPEAKER.x, SPEAKER.y, SPEAKER.z);
    [SPEAKER, mirrored].map(|at| Heard::new(head, monitor.at(screen + at), monitor.scale))
}

/// What the filter is told.
#[derive(Clone, Copy)]
pub(super) struct Scene {
    speakers: [Heard; 2],
    hall: bool,
}

impl Scene {
    fn new(mut speakers: [Heard; 2], hall: bool) -> Self {
        if hall {
            speakers.iter_mut().for_each(|s| s.gain *= IN_HALL);
        }
        Self { speakers, hall }
    }
}

/// Turns down what is too loud, both ears alike.
struct Limiter {
    level: f32,
    release: f32,
}

impl Limiter {
    fn new(rate: u32) -> Self {
        Self { level: 1.0, release: 1.0 - (-1.0 / (RELEASE * rate as f32)).exp() }
    }

    fn run(&mut self, (left, right): (f32, f32)) -> [f32; 2] {
        self.level += (1.0 - self.level) * self.release;
        let peak = left.abs().max(right.abs());
        if peak * self.level > 1.0 {
            self.level = 1.0 / peak;
        }
        [left, right].map(|sample| (sample * self.level).clamp(-1.0, 1.0))
    }
}

pub(super) struct Spatial {
    processor: HrtfProcessor,
    reverb: Reverb,
    limiter: Limiter,
    scene: Arc<Mutex<Scene>>,
    last: Scene,
    history: [Vec<f32>; 2],
    /// What is still short of a block, for each speaker.
    input: [Vec<f32>; 2],
    block: Vec<(f32, f32)>,
    /// What is done and not yet played.
    ready: VecDeque<f32>,
}

impl Spatial {
    pub(super) fn new(rate: u32, scene: Arc<Mutex<Scene>>) -> Option<Self> {
        let sphere = HrirSphere::new(HEAD, rate)
            .inspect_err(|e| tracing::warn!("HRTF: {e:?}"))
            .ok()?;
        let last = *scene.lock().unwrap();
        Some(Self {
            processor: HrtfProcessor::new(sphere, BLOCK),
            reverb: Reverb::new(rate),
            limiter: Limiter::new(rate),
            scene,
            last,
            history: Default::default(),
            input: Default::default(),
            block: vec![(0.0, 0.0); BLOCK],
            ready: VecDeque::new(),
        })
    }

    /// Interleaved stereo, in place. Late by what did not fill a block.
    pub(super) fn run(&mut self, output: &mut [f32]) {
        for frame in output.as_chunks::<2>().0 {
            self.input[0].push(frame[0]);
            self.input[1].push(frame[1]);
        }
        let scene = self.scene.try_lock().map_or(self.last, |scene| *scene);
        while self.input[0].len() >= BLOCK {
            self.block.fill((0.0, 0.0));
            let input = [&self.input[0][..BLOCK], &self.input[1][..BLOCK]];
            self.reverb.run(scene.hall, input, &mut self.block);
            for i in 0..2 {
                self.processor.process_samples(HrtfContext {
                    source: &self.input[i][..BLOCK],
                    output: &mut self.block,
                    new_sample_vector: scene.speakers[i].vector(),
                    prev_sample_vector: self.last.speakers[i].vector(),
                    new_gain: scene.speakers[i].gain,
                    prev_gain: self.last.speakers[i].gain,
                    history: &mut self.history[i],
                });
                self.input[i].drain(..BLOCK);
            }
            self.last = scene;
            for &frame in &self.block {
                self.ready.extend(self.limiter.run(frame));
            }
        }
        let short = output.len().saturating_sub(self.ready.len());
        output[..short].fill(0.0);
        for sample in &mut output[short..] {
            *sample = self.ready.pop_front().unwrap_or(0.0);
        }
    }
}

/// Keeps the sink's filter as the setting and the stream have it.
#[derive(Default)]
pub(super) struct Sound {
    scene: Option<Arc<Mutex<Scene>>>,
    /// What the filter was made for.
    rate: u32,
}

impl Sound {
    pub(super) fn update(&mut self, audio: &AudioSink, heard: Option<[Heard; 2]>) {
        let rate = audio.sample_rate() as u32;
        let heard = heard.filter(|_| crate::settings::get().spatial_audio && rate > 0);
        let Some(heard) = heard else {
            if self.scene.take().is_some() {
                audio.set_filter(None);
            }
            return;
        };
        let scene = Scene::new(heard, crate::player::vr::room::shapes().is_hall());
        if let Some(shared) = self.scene.as_ref().filter(|_| rate == self.rate) {
            *shared.lock().unwrap() = scene;
            return;
        }
        let shared = Arc::new(Mutex::new(scene));
        let spatial = Spatial::new(rate, Arc::clone(&shared));
        self.scene = spatial.is_some().then_some(shared);
        self.rate = rate;
        audio.set_filter(spatial.map(|mut spatial| {
            Box::new(move |output: &mut [f32]| spatial.run(output)) as retro_core::audio::Filter
        }));
    }
}

#[cfg(test)]
#[path = "../../../tests/sound_tests.rs"]
mod tests;
