//! The GPU's time for the headset's frames: what the frame report's times (the CPU's) leave out.
//! A frame writes five timestamps: where its GPU work starts (before the left eye's model), and for
//! each eye where its own passes start (the blur, the picture, what stands over it) and where they
//! end. They are resolved into a buffer that is read back a frame or two later, so nothing waits
//! for the GPU. Only on a device opened with [`wgpu::Features::TIMESTAMP_QUERY`] (the headset asks
//! for it where the adapter has it), and only while the `GPU_TIMES` switch is on (`switches`).
//!
//! The frame's span runs from its first timestamp to its last: it counts the GPU's own work and
//! any time it waited between the frame's submissions for the CPU to send the next. The eyes' own
//! passes are the part of it the headset's drawing adds over the model (the model's picture is
//! the rest).

use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::Duration;

use egui_wgpu::wgpu;
use serde_json::{Value, json};

/// Bytes of one timestamp.
const STAMP: u64 = 8;

/// The timestamps a frame writes: the frame's start, then each eye's own passes' start and end.
pub(crate) const STAMPS: u32 = 5;

/// Where the frame's start is written.
pub(crate) const FRAME_START: u32 = 0;

/// Where eye `eye`'s own passes' start is written (its end is the next one).
pub(crate) fn eye_start(eye: usize) -> u32 {
    1 + 2 * u32::try_from(eye.min(1)).unwrap_or(1)
}

/// Frames whose timestamps can wait to be read back at once.
const RING: usize = 4;

/// Frames kept for the spread `vr.state` gives (about five seconds at 72 a second).
const KEPT: usize = 360;

/// A read-back buffer's state.
const FREE: u8 = 0;
/// Its copy was recorded this frame; it is mapped once that frame was submitted.
const COPIED: u8 = 1;
const MAPPING: u8 = 2;
const MAPPED: u8 = 3;
/// The map failed; the buffer is used again.
const FAILED: u8 = 4;

/// The GPU's time for one frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GpuFrame {
    /// From the frame's first timestamp to its last (the right eye's own passes' end).
    pub span: Duration,
    /// The eyes' own passes (both), from each one's start to its end.
    pub eyes: Duration,
}

struct Readback {
    buffer: wgpu::Buffer,
    state: Arc<AtomicU8>,
}

/// The frame's timestamps and their read-back.
pub(crate) struct GpuTimer {
    set: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    ring: Vec<Readback>,
    /// Nanoseconds per timestamp tick.
    period: f64,
    /// This frame is timed.
    on: bool,
    /// The timestamps written this frame (bit `i` for timestamp `i`).
    written: u32,
    last: Option<GpuFrame>,
    recent: VecDeque<GpuFrame>,
}

impl GpuTimer {
    /// A timer for `device`, or `None` where it has no timestamp queries.
    pub(crate) fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Option<GpuTimer> {
        if !device.features().contains(wgpu::Features::TIMESTAMP_QUERY) {
            return None;
        }
        let bytes = u64::from(STAMPS) * STAMP;
        let set = device.create_query_set(&wgpu::QuerySetDescriptor { label: Some("sc_vr_gpu_time"), ty: wgpu::QueryType::Timestamp, count: STAMPS });
        let resolve = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sc_vr_gpu_time_resolve"),
            size: bytes,
            usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let ring = (0..RING)
            .map(|_| Readback {
                buffer: device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("sc_vr_gpu_time_read"),
                    size: bytes,
                    usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                    mapped_at_creation: false,
                }),
                state: Arc::new(AtomicU8::new(FREE)),
            })
            .collect();
        Some(GpuTimer {
            set,
            resolve,
            ring,
            period: f64::from(queue.get_timestamp_period()),
            on: false,
            written: 0,
            last: None,
            recent: VecDeque::with_capacity(KEPT),
        })
    }

    /// Start a frame: read back what earlier frames' timestamps finished, map the buffers the last
    /// frame filled (it has been submitted since), and time this frame when `on`. The map
    /// callbacks run as the device is maintained (each submission does, and the host's polls):
    /// nothing here polls or waits.
    pub(crate) fn begin(&mut self, on: bool) {
        for r in &mut self.ring {
            match r.state.load(Ordering::Acquire) {
                COPIED => {
                    r.state.store(MAPPING, Ordering::Release);
                    let state = r.state.clone();
                    r.buffer.slice(..).map_async(wgpu::MapMode::Read, move |done| {
                        state.store(if done.is_ok() { MAPPED } else { FAILED }, Ordering::Release);
                    });
                }
                MAPPED => {
                    // A range that cannot be read gives no time this frame.
                    let stamps: Vec<u64> = match r.buffer.slice(..).get_mapped_range() {
                        Ok(view) => view.as_chunks::<{ STAMP as usize }>().0.iter().map(|b| u64::from_le_bytes(*b)).collect(),
                        Err(_) => Vec::new(),
                    };
                    r.buffer.unmap();
                    if let Some(frame) = frame_of(&stamps, self.period) {
                        self.last = Some(frame);
                        if self.recent.len() >= KEPT {
                            self.recent.pop_front();
                        }
                        self.recent.push_back(frame);
                    }
                    r.state.store(FREE, Ordering::Release);
                }
                FAILED => r.state.store(FREE, Ordering::Release),
                _ => {}
            }
        }
        // Nothing is timed with no buffer free to read it back.
        self.on = on && self.ring.iter().any(|r| r.state.load(Ordering::Acquire) == FREE);
        self.written = 0;
        if !on {
            self.last = None;
            self.recent.clear();
        }
    }

    /// This frame is timed ([`GpuTimer::begin`]).
    pub(crate) fn on(&self) -> bool {
        self.on
    }

    /// Timestamp `index` written into `encoder` now: at the start of a compute pass that does
    /// nothing else (no render pass needs to begin there). Nothing while the frame is not timed.
    pub(crate) fn mark(&mut self, encoder: &mut wgpu::CommandEncoder, index: u32) {
        if !self.on || index >= STAMPS {
            return;
        }
        let pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("sc_vr_gpu_time"),
            timestamp_writes: Some(wgpu::ComputePassTimestampWrites {
                query_set: &self.set,
                beginning_of_pass_write_index: Some(index),
                end_of_pass_write_index: None,
            }),
        });
        drop(pass);
        self.written |= 1 << index;
    }

    /// The timestamp writes of a render pass that writes timestamp `index` as it ends; `None`
    /// while the frame is not timed.
    pub(crate) fn at_end(&mut self, index: u32) -> Option<wgpu::RenderPassTimestampWrites<'_>> {
        if !self.on || index >= STAMPS {
            return None;
        }
        self.written |= 1 << index;
        Some(wgpu::RenderPassTimestampWrites { query_set: &self.set, beginning_of_pass_write_index: None, end_of_pass_write_index: Some(index) })
    }

    /// End the frame in `encoder` (the last it submits): its timestamps copied into a free
    /// read-back buffer, mapped next frame. Only a frame that wrote all of them is read.
    pub(crate) fn finish(&mut self, encoder: &mut wgpu::CommandEncoder) {
        let all = (1 << STAMPS) - 1;
        if !self.on || self.written & all != all {
            return;
        }
        let Some(r) = self.ring.iter_mut().find(|r| r.state.load(Ordering::Acquire) == FREE) else { return };
        encoder.resolve_query_set(&self.set, 0..STAMPS, &self.resolve, 0);
        encoder.copy_buffer_to_buffer(&self.resolve, 0, &r.buffer, 0, u64::from(STAMPS) * STAMP);
        r.state.store(COPIED, Ordering::Release);
        self.on = false;
    }

    /// The last frame read back.
    pub(crate) fn last(&self) -> Option<GpuFrame> {
        self.last
    }

    /// For `vr.state`: the last frame's span and the eyes' own passes (ms), and over the frames
    /// read back lately (`frames`) the median, the 95th percentile and the longest of each.
    pub(crate) fn json(&self) -> Value {
        let ms = |d: Duration| d.as_secs_f64() * 1000.0;
        let spread = |take: fn(&GpuFrame) -> Duration| {
            let mut v: Vec<f64> = self.recent.iter().map(|f| ms(take(f))).collect();
            v.sort_by(f64::total_cmp);
            let at = |q: f64| v.get(((v.len().saturating_sub(1)) as f64 * q).round() as usize).copied().unwrap_or(0.0);
            [at(0.5), at(0.95), v.last().copied().unwrap_or(0.0)]
        };
        json!({
            "span_ms": self.last.map(|f| ms(f.span)),
            "eyes_ms": self.last.map(|f| ms(f.eyes)),
            "frames": self.recent.len(),
            "span_ms_spread": spread(|f| f.span),
            "eyes_ms_spread": spread(|f| f.eyes),
        })
    }
}

/// One frame's GPU time from its `stamps` ([`STAMPS`] of them, in ticks of `period` nanoseconds);
/// `None` where one is missing or they are out of order.
fn frame_of(stamps: &[u64], period: f64) -> Option<GpuFrame> {
    let &[start, a0, b0, a1, b1] = stamps.get(..STAMPS as usize)? else { return None };
    let ordered = start > 0 && start <= a0 && a0 <= b0 && b0 <= a1 && a1 <= b1;
    if !ordered || !(period.is_finite() && period > 0.0) {
        return None;
    }
    let time = |ticks: u64| Duration::from_nanos(((ticks as f64) * period).round().clamp(0.0, 1e12) as u64);
    Some(GpuFrame { span: time(b1 - start), eyes: time((b0 - a0) + (b1 - a1)) })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The span runs from the frame's start to the right eye's end; the eyes' own passes are
    /// their two runs added.
    #[test]
    fn a_frame_is_timed_from_its_start_to_the_right_eyes_end() {
        let f = frame_of(&[1_000, 4_000, 5_000, 9_000, 9_500], 2.0).expect("timed");
        assert_eq!(f.span, Duration::from_nanos(17_000));
        assert_eq!(f.eyes, Duration::from_nanos(3_000));
        assert_eq!((eye_start(0), eye_start(1)), (1, 3));
    }

    /// A missing timestamp, one out of order or a tick of no length gives no time.
    #[test]
    fn missing_or_reversed_timestamps_give_none() {
        assert_eq!(frame_of(&[0, 1, 2, 3, 4], 1.0), None);
        assert_eq!(frame_of(&[1, 3, 2, 4, 5], 1.0), None);
        assert_eq!(frame_of(&[1, 2, 3], 1.0), None);
        assert_eq!(frame_of(&[1, 2, 3, 4, 5], 0.0), None);
    }
}
