//! Android's audio output, opened without cpal to get at its timestamps.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use anyhow::Result;
use ndk::audio::{
    AudioCallbackResult, AudioDirection, AudioFormat, AudioStream, AudioStreamBuilder, Clockid,
};
use ringbuf::{HeapCons, traits::*};
use tracing::{info, warn};

use crate::audio::{STREAM_DEAD_ERRORS, SharedFilter, Volume, finish_buffer, run_filter};

const RATE: i32 = 44100;
const FRAMES: i32 = 512;
/// Callbacks between two looks at the latency.
const LATENCY_PERIOD: u32 = 40;
/// Changes below this, in ms, are jitter.
const LATENCY_SLACK: f32 = 25.0;

fn monotonic_ns() -> i64 {
    let mut ts = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `ts` is valid for the call to write.
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut ts) };
    ts.tv_sec as i64 * 1_000_000_000 + ts.tv_nsec as i64
}

/// When the next frame written is heard, in ms from now.
fn latency_ms(stream: &AudioStream) -> Option<u32> {
    let ts = stream.timestamp(Clockid::Monotonic).ok()?;
    let ahead = (stream.frames_written() - ts.frame_position) * 1000 / RATE as i64;
    let ms = ahead - (monotonic_ns() - ts.time_nanoseconds) / 1_000_000;
    (0..3000).contains(&ms).then_some(ms as u32)
}

pub fn open(
    mut consumer: HeapCons<f32>,
    volume: Volume,
    filter: SharedFilter,
    errors: Arc<AtomicU32>,
    latency: Arc<AtomicU32>,
) -> Result<(f32, AudioStream)> {
    let mut calls = 0u32;
    let mut smooth = 0.0f32;
    let stream = AudioStreamBuilder::new()?
        .direction(AudioDirection::Output)
        .channel_count(2)
        .format(AudioFormat::PCM_Float)
        .sample_rate(RATE)
        .frames_per_data_callback(FRAMES)
        .buffer_capacity_in_frames(FRAMES * 2)
        .data_callback(Box::new(move |stream, data, frames| {
            // SAFETY: AAudio hands over `frames` stereo frames of floats.
            let output =
                unsafe { std::slice::from_raw_parts_mut(data.cast::<f32>(), frames as usize * 2) };
            let count = consumer.pop_slice(output);
            finish_buffer(output, count, volume.get());
            run_filter(&filter, output);
            calls = calls.wrapping_add(1);
            if calls.is_multiple_of(LATENCY_PERIOD)
                && let Some(ms) = latency_ms(stream)
            {
                let ms = ms as f32;
                smooth = if smooth == 0.0 { ms } else { smooth * 0.75 + ms * 0.25 };
                let known = latency.load(Ordering::Relaxed) as f32;
                if (smooth - known).abs() > LATENCY_SLACK {
                    latency.store(smooth as u32, Ordering::Relaxed);
                }
            }
            AudioCallbackResult::Continue
        }))
        .error_callback(Box::new(move |_, e| {
            warn!("audio stream error: {e}");
            // The stream is closed for good.
            errors.store(STREAM_DEAD_ERRORS, Ordering::Relaxed);
        }))
        .open_stream()?;
    stream.request_start()?;
    info!("AAudio: rate={} frames={FRAMES}", stream.sample_rate());
    Ok((stream.sample_rate() as f32, stream))
}
