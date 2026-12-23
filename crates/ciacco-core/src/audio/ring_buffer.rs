//! Lock-free, zero-allocation ring buffers for real-time audio transfer and FFT capture.
//!
//! Implemented using atomic `u32` sample slots (`f32::to_bits` / `f32::from_bits`)
//! so the audio output callback never allocates and never blocks on a mutex.

use std::sync::atomic::{fence, AtomicBool, AtomicU32, AtomicUsize, Ordering};

/// Isolates producer/consumer cursors on separate cache lines to avoid SPSC false sharing.
#[repr(align(64))]
struct CachePadded<T>(T);

/// A forward flush target, ignoring stale duplicates behind `read` whose
/// wrapping distance is negative as an `isize`. Consecutive flushes pending
/// before a callback can legitimately sit more than one ring ahead.
fn flush_target_ahead(read: usize, target: usize) -> bool {
    (target.wrapping_sub(read) as isize) > 0
}

/// Single-Producer Single-Consumer (SPSC) lock-free ring buffer for interleaved `f32` PCM samples.
pub struct PcmRingBuffer {
    buf: Box<[AtomicU32]>,
    capacity: usize,
    mask: usize,
    read_pos: CachePadded<AtomicUsize>,
    write_pos: CachePadded<AtomicUsize>,
    flush_pending: AtomicBool,
    flush_target: AtomicUsize,
}

impl PcmRingBuffer {
    /// Creates a new ring buffer. `capacity` is rounded up to the next power of two (min 1024).
    pub fn new(capacity: usize) -> Self {
        let cap = capacity.max(1024).next_power_of_two();
        let buf = (0..cap)
            .map(|_| AtomicU32::new(0))
            .collect::<Vec<_>>()
            .into_boxed_slice();
        Self {
            buf,
            capacity: cap,
            mask: cap - 1,
            read_pos: CachePadded(AtomicUsize::new(0)),
            write_pos: CachePadded(AtomicUsize::new(0)),
            flush_pending: AtomicBool::new(false),
            flush_target: AtomicUsize::new(0),
        }
    }

    /// Consumer cursor including a flush the callback has not applied yet.
    /// `request_flush(true)` publishes the current write cursor and the consumer
    /// jumps there before reading, so the dead pre-flush samples must not count
    /// as unread data or used space.
    fn consumer_read(&self) -> usize {
        let read = self.read_pos.0.load(Ordering::Acquire);
        if !self.flush_pending.load(Ordering::Acquire) {
            return read;
        }
        let target = self.flush_target.load(Ordering::Acquire);
        if flush_target_ahead(read, target) {
            target
        } else {
            read
        }
    }

    /// Number of samples currently available to read.
    pub fn available_read(&self) -> usize {
        let write = self.write_pos.0.load(Ordering::Acquire);
        write.wrapping_sub(self.consumer_read()).min(self.capacity)
    }

    /// Number of samples that can currently be pushed without overwriting unread data.
    pub fn available_write(&self) -> usize {
        self.capacity.saturating_sub(self.available_read())
    }

    /// Producer side: pushes as many whole frames from `samples` as fit. Returns count pushed.
    /// Frame alignment keeps 5.1/7.1 interleaving intact when the capacity is not a
    /// multiple of the channel count.
    pub fn push_slice(&self, samples: &[f32], channels: usize) -> usize {
        let ch = channels.max(1);
        let write = self.write_pos.0.load(Ordering::Relaxed);
        let used = write.wrapping_sub(self.consumer_read());
        let free = self.capacity.saturating_sub(used);
        let to_write = samples.len().min(free) / ch * ch;

        for (i, &sample) in samples[..to_write].iter().enumerate() {
            let idx = write.wrapping_add(i) & self.mask;
            self.buf[idx].store(sample.to_bits(), Ordering::Relaxed);
        }

        self.write_pos
            .0
            .store(write.wrapping_add(to_write), Ordering::Release);
        to_write
    }

    /// Consumer side (real-time audio callback): pops up to `out.len()` whole frames into `out`.
    /// Never allocates, never locks.
    pub fn pop_slice(&self, out: &mut [f32], channels: usize) -> usize {
        let ch = channels.max(1);
        let mut read = self.read_pos.0.load(Ordering::Relaxed);
        let mut retries = 0;
        loop {
            if self.flush_pending.swap(false, Ordering::AcqRel) {
                let target = self.flush_target.load(Ordering::Acquire);
                // The flag can refer to a target the previous callback already
                // used; a newer forward flush replaces any earlier pending one.
                if flush_target_ahead(read, target) {
                    read = target;
                    self.read_pos.0.store(read, Ordering::Release);
                }
            }

            let write = self.write_pos.0.load(Ordering::Acquire);
            let available = write.wrapping_sub(read);
            let to_read = out.len().min(available) / ch * ch;

            for (i, slot) in out[..to_read].iter_mut().enumerate() {
                let idx = read.wrapping_add(i) & self.mask;
                *slot = f32::from_bits(self.buf[idx].load(Ordering::Relaxed));
            }

            // A flush published while this copy ran may have already freed the
            // slots just read for post-flush pushes (push_slice credits the
            // pending target). Discard the mixed copy and restart from the new
            // target instead of returning overwritten samples. The fence pairs
            // with the one in request_flush so observing any post-flush slot
            // implies this flag load observes the pending flush.
            if to_read > 0 {
                fence(Ordering::SeqCst);
                if self.flush_pending.load(Ordering::Acquire) {
                    let target = self.flush_target.load(Ordering::Acquire);
                    if flush_target_ahead(read, target) {
                        retries += 1;
                        if retries <= 4 {
                            continue;
                        }
                        return 0;
                    }
                }
            }

            self.read_pos
                .0
                .store(read.wrapping_add(to_read), Ordering::Release);
            return to_read;
        }
    }

    /// Producer side: scales every buffered, not-yet-consumed sample by `factor`.
    /// Called by the producer thread only, so no concurrent push can land mid-scan; a
    /// concurrent consumer sees each slot either pre- or post-scale, never torn.
    pub fn scale_unread(&self, factor: f32) {
        if !factor.is_finite() || (factor - 1.0).abs() <= f32::EPSILON {
            return;
        }
        // Start from the effective (post-flush) cursor: raw read_pos..write_pos
        // can span more than one ring while a flush is pending, which would
        // scale post-flush samples twice.
        let read = self.consumer_read();
        let write = self.write_pos.0.load(Ordering::Acquire);
        let len = write.wrapping_sub(read).min(self.capacity);
        for i in 0..len {
            let idx = read.wrapping_add(i) & self.mask;
            let sample = f32::from_bits(self.buf[idx].load(Ordering::Relaxed));
            self.buf[idx].store((sample * factor).to_bits(), Ordering::Relaxed);
        }
    }

    /// Requests the consumer to discard all currently buffered samples up to the current write cursor.
    /// If `consumer_active` is false (no output stream running), clears immediately.
    pub fn request_flush(&self, consumer_active: bool) {
        let write = self.write_pos.0.load(Ordering::Acquire);
        if consumer_active {
            self.flush_target.store(write, Ordering::Release);
            self.flush_pending.store(true, Ordering::Release);
            // Paired with pop_slice's post-copy fence: post-flush slot stores
            // cannot become visible before this flag.
            fence(Ordering::SeqCst);
        } else {
            self.flush_pending.store(false, Ordering::Release);
            self.read_pos.0.store(write, Ordering::Release);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::sync::Arc;
    use std::thread;

    #[test]
    fn request_flush_with_active_consumer_discards_only_pre_flush_samples() {
        let ring = Arc::new(PcmRingBuffer::new(1024));
        let (ready_tx, ready_rx) = mpsc::channel();

        let producer_ring = Arc::clone(&ring);
        let producer = thread::spawn(move || {
            // Pre-flush samples are queued but never popped before the flush request.
            for i in 0..128 {
                producer_ring.push_slice(&[i as f32], 1);
            }
            producer_ring.request_flush(true);
            let post: Vec<f32> = (0..10).map(|i| 1000.0 + i as f32).collect();
            assert_eq!(producer_ring.push_slice(&post, 1), post.len());
            ready_tx.send(()).unwrap();
        });

        // The consumer only starts after the flush request and the post-flush pushes.
        ready_rx.recv().unwrap();
        let mut out = [0.0_f32; 64];
        let popped = ring.pop_slice(&mut out, 1);
        producer.join().unwrap();

        let expected: Vec<f32> = (0..10).map(|i| 1000.0 + i as f32).collect();
        assert_eq!(&out[..popped], expected.as_slice());
        assert_eq!(ring.available_read(), 0);
    }

    #[test]
    fn duplicate_flush_notification_never_replays_consumed_samples() {
        for cursor in [0, usize::MAX - 1] {
            let ring = PcmRingBuffer::new(1024);
            ring.read_pos.0.store(cursor, Ordering::Relaxed);
            ring.write_pos.0.store(cursor, Ordering::Relaxed);

            assert_eq!(ring.push_slice(&[1.0, 2.0], 1), 2);
            ring.request_flush(true);
            assert_eq!(ring.push_slice(&[3.0, 4.0], 1), 2);
            let mut first = [0.0];
            assert_eq!(ring.pop_slice(&mut first, 1), 1);
            assert_eq!(first, [3.0]);

            // A newer flush can publish its target while the consumer is
            // handling the earlier flag. The next callback may then see the
            // newer flag for a target it already applied.
            ring.flush_pending.store(true, Ordering::Release);
            let mut remaining = [0.0; 2];
            let count = ring.pop_slice(&mut remaining, 1);
            assert_eq!(&remaining[..count], &[4.0]);
        }
    }

    #[test]
    fn pending_flush_frees_ring_space_for_post_flush_audio() {
        let ring = PcmRingBuffer::new(1024);
        let stale: Vec<f32> = (0..1024).map(|i| i as f32).collect();
        assert_eq!(ring.push_slice(&stale, 1), stale.len());
        assert_eq!(ring.available_write(), 0);

        // The callback has not run yet: the pending flush target is the true
        // consumer cursor, so the dead samples must not block the producer.
        ring.request_flush(true);
        assert_eq!(ring.available_read(), 0);
        assert_eq!(ring.available_write(), ring.capacity);

        let fresh = [7.0_f32, 8.0];
        assert_eq!(ring.push_slice(&fresh, 1), fresh.len());
        assert_eq!(ring.available_read(), fresh.len());

        let mut out = [0.0_f32; 4];
        assert_eq!(ring.pop_slice(&mut out, 1), fresh.len());
        assert_eq!(
            &out[..fresh.len()],
            &fresh,
            "pop must return the post-flush samples, not stale ones"
        );
        assert_eq!(ring.available_read(), 0);
    }

    #[test]
    fn scale_unread_applies_once_to_post_flush_audio() {
        let ring = PcmRingBuffer::new(1024);
        let stale = vec![1.0_f32; 1024];
        assert_eq!(ring.push_slice(&stale, 1), stale.len());
        ring.request_flush(true);
        let fresh = [2.0_f32; 4];
        assert_eq!(ring.push_slice(&fresh, 1), fresh.len());
        ring.scale_unread(4.0);
        let mut out = [0.0_f32; 8];
        assert_eq!(ring.pop_slice(&mut out, 1), fresh.len());
        assert_eq!(&out[..fresh.len()], &[8.0; 4]);
    }

    #[test]
    fn request_flush_without_consumer_clears_immediately() {
        let ring = PcmRingBuffer::new(1024);
        ring.push_slice(&[1.0, 2.0, 3.0, 4.0], 1);
        ring.request_flush(false);

        let mut out = [0.0_f32; 8];
        assert_eq!(
            ring.pop_slice(&mut out, 1),
            0,
            "flush without a consumer must drop buffered samples immediately"
        );

        ring.push_slice(&[5.0, 6.0, 7.0], 1);
        let popped = ring.pop_slice(&mut out, 1);
        assert_eq!(&out[..popped], &[5.0, 6.0, 7.0]);
    }

    #[test]
    fn spsc_ring_under_concurrent_pressure_preserves_sequence_across_flushes() {
        use std::sync::atomic::{AtomicBool, Ordering as AtomicOrdering};

        const TAG: f32 = 65_536.0;
        let ring = Arc::new(PcmRingBuffer::new(1024));
        let done = Arc::new(AtomicBool::new(false));

        let producer_ring = Arc::clone(&ring);
        let producer_done = Arc::clone(&done);
        let producer = thread::spawn(move || {
            let channels = 2_usize;
            let mut generation = 1_u64;
            let mut counter = 0_u64;
            let mut pushed_frames = 0_u64;
            let mut chunk = Vec::with_capacity(128);
            while pushed_frames < 200_000 {
                chunk.clear();
                let frames = 1 + (pushed_frames as usize % 63);
                for _ in 0..frames {
                    let value = generation as f32 * TAG + counter as f32;
                    chunk.push(value);
                    chunk.push(-value);
                    counter += 1;
                }
                let mut offset = 0;
                while offset < chunk.len() {
                    let pushed = producer_ring.push_slice(&chunk[offset..], channels);
                    if pushed == 0 {
                        thread::yield_now();
                        continue;
                    }
                    offset += pushed;
                    pushed_frames += (pushed / channels) as u64;
                }
                if pushed_frames % 8192 < frames as u64 {
                    producer_ring.request_flush(true);
                    generation += 1;
                    counter = 0;
                }
            }
            producer_done.store(true, AtomicOrdering::Release);
        });

        let mut out = vec![0.0_f32; 1024];
        let mut last_generation = 0_u64;
        let mut last_counter: Option<u64> = None;
        while !done.load(AtomicOrdering::Acquire) || ring.available_read() > 0 {
            let popped = ring.pop_slice(&mut out, 2);
            if popped == 0 {
                thread::yield_now();
                continue;
            }
            for frame in out[..popped].chunks_exact(2) {
                let left = frame[0];
                assert_eq!(left, -frame[1], "channel pair corrupted");
                let generation = (left / TAG).floor() as u64;
                let counter = (left - generation as f32 * TAG).round() as u64;
                assert!(counter < 65_536, "counter overflow {counter}");
                assert!(
                    generation >= last_generation,
                    "samples reordered: gen {generation} after {last_generation}"
                );
                if generation > last_generation {
                    last_generation = generation;
                    last_counter = None;
                }
                if let Some(prev) = last_counter {
                    assert_eq!(
                        counter,
                        prev + 1,
                        "gap or duplicate inside generation {generation}"
                    );
                }
                last_counter = Some(counter);
            }
        }
        producer.join().expect("producer thread");
    }

    #[test]
    fn consecutive_pending_flushes_discard_stale_and_post_flush_audio() {
        let ring = PcmRingBuffer::new(1024);
        let stale = vec![1.0_f32; 1024];
        assert_eq!(ring.push_slice(&stale, 1), stale.len());
        ring.request_flush(true);
        let flushed = vec![2.0_f32; 1024];
        assert_eq!(ring.push_slice(&flushed, 1), flushed.len());
        // A second flush before any callback pops is more than one ring ahead
        // of the raw read cursor and must still replace the pending target.
        ring.request_flush(true);

        assert_eq!(ring.available_read(), 0);
        assert_eq!(ring.available_write(), ring.capacity);

        let mut out = [0.0_f32; 64];
        assert_eq!(
            ring.pop_slice(&mut out, 1),
            0,
            "pop must not replay discarded generations"
        );
        assert_eq!(ring.available_read(), 0);

        let fresh = [7.0_f32, 8.0, 9.0, 10.0];
        assert_eq!(ring.push_slice(&fresh, 1), fresh.len());
        assert_eq!(ring.available_read(), fresh.len());
        assert_eq!(ring.pop_slice(&mut out, 1), fresh.len());
        assert_eq!(&out[..fresh.len()], &fresh);
        assert_eq!(ring.available_read(), 0);
    }

    #[test]
    fn consecutive_pending_flushes_scale_only_the_newest_post_flush_audio() {
        let ring = PcmRingBuffer::new(1024);
        assert_eq!(ring.push_slice(&vec![1.0_f32; 1024], 1), 1024);
        ring.request_flush(true);
        assert_eq!(ring.push_slice(&vec![2.0_f32; 1024], 1), 1024);
        ring.request_flush(true);

        // Everything in the ring predates the second flush: scaling must leave
        // those discarded slots untouched.
        ring.scale_unread(3.0);
        assert!(
            ring.buf
                .iter()
                .all(|slot| slot.load(Ordering::Relaxed) == 2.0_f32.to_bits()),
            "scale_unread rewrote discarded slots"
        );

        let fresh = [4.0_f32; 4];
        assert_eq!(ring.push_slice(&fresh, 1), fresh.len());
        ring.scale_unread(0.5);
        let mut out = [0.0_f32; 8];
        assert_eq!(ring.pop_slice(&mut out, 1), fresh.len());
        assert_eq!(&out[..fresh.len()], &[2.0_f32; 4]);
        assert!(
            ring.buf[4..]
                .iter()
                .all(|slot| slot.load(Ordering::Relaxed) == 2.0_f32.to_bits()),
            "scale_unread touched slots outside the post-flush range"
        );
    }

    #[test]
    fn spsc_back_to_back_flushes_never_mix_or_deadlock() {
        use std::sync::atomic::{AtomicBool, Ordering as AtomicOrdering};
        use std::time::{Duration, Instant};

        const TAG: f32 = 1024.0;
        let ring = Arc::new(PcmRingBuffer::new(1024));
        let done = Arc::new(AtomicBool::new(false));
        let abort = Arc::new(AtomicBool::new(false));

        let producer_ring = Arc::clone(&ring);
        let producer_done = Arc::clone(&done);
        let producer_abort = Arc::clone(&abort);
        let producer = thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(10);
            let channels = 2_usize;
            let mut generation = 1_u64;
            let mut counter = 0_u64;
            let mut total_frames = 0_u64;
            let mut cycle = 0_u64;
            let mut chunk = Vec::with_capacity(128);
            let push_all = |ring: &PcmRingBuffer, chunk: &[f32], total: &mut u64| {
                let mut offset = 0;
                while offset < chunk.len() {
                    let pushed = ring.push_slice(&chunk[offset..], channels);
                    if pushed == 0 {
                        if Instant::now() >= deadline {
                            return false;
                        }
                        thread::yield_now();
                        continue;
                    }
                    offset += pushed;
                    *total += (pushed / channels) as u64;
                }
                true
            };
            while total_frames < 20_000 {
                if Instant::now() >= deadline {
                    break;
                }
                let frames = if cycle.is_multiple_of(5) {
                    480
                } else {
                    1 + (cycle as usize % 37)
                };
                chunk.clear();
                for _ in 0..frames {
                    let value = generation as f32 * TAG + counter as f32;
                    chunk.push(value);
                    chunk.push(-value);
                    counter += 1;
                }
                if !push_all(&producer_ring, &chunk, &mut total_frames) {
                    break;
                }
                cycle += 1;
                if cycle.is_multiple_of(4) {
                    // Flush twice before any callback is guaranteed to pop: the
                    // second target sits more than one ring past the raw cursor.
                    producer_ring.request_flush(true);
                    generation += 1;
                    let doomed: Vec<f32> = (0..8)
                        .flat_map(|i| {
                            let value = generation as f32 * TAG + i as f32;
                            [value, -value]
                        })
                        .collect();
                    if !push_all(&producer_ring, &doomed, &mut total_frames) {
                        break;
                    }
                    producer_ring.request_flush(true);
                    generation += 1;
                    counter = 0;
                }
            }
            if Instant::now() >= deadline {
                producer_abort.store(true, AtomicOrdering::Release);
            }
            producer_done.store(true, AtomicOrdering::Release);
        });

        let mut out = vec![0.0_f32; 128];
        let mut last_generation = 0_u64;
        let mut last_counter: Option<u64> = None;
        let deadline = Instant::now() + Duration::from_secs(10);
        while (!done.load(AtomicOrdering::Acquire) || ring.available_read() > 0)
            && !abort.load(AtomicOrdering::Acquire)
        {
            assert!(Instant::now() < deadline, "consumer stalled");
            let popped = ring.pop_slice(&mut out, 2);
            if popped == 0 {
                thread::yield_now();
                continue;
            }
            let mut generation_in_pop = None;
            for frame in out[..popped].chunks_exact(2) {
                let left = frame[0];
                assert_eq!(left, -frame[1], "channel pair corrupted");
                let generation = (left / TAG).floor() as u64;
                let counter = (left - generation as f32 * TAG).round() as u64;
                assert!(counter < TAG as u64, "counter overflow {counter}");
                if let Some(seen) = generation_in_pop {
                    assert_eq!(generation, seen, "one pop mixed generations");
                }
                generation_in_pop = Some(generation);
                assert!(
                    generation >= last_generation,
                    "stale generation {generation} after {last_generation}"
                );
                if generation > last_generation {
                    assert_eq!(
                        counter, 0,
                        "generation {generation} did not start at counter 0"
                    );
                    last_generation = generation;
                    last_counter = None;
                }
                if let Some(prev) = last_counter {
                    assert_eq!(
                        counter,
                        prev + 1,
                        "gap or duplicate inside generation {generation}"
                    );
                }
                last_counter = Some(counter);
            }
        }
        producer.join().expect("producer thread");
        assert!(
            !abort.load(AtomicOrdering::Acquire),
            "producer blocked on a flushed ring"
        );
    }

    #[test]
    fn push_and_pop_stay_frame_aligned_for_multichannel_audio() {
        let ring = PcmRingBuffer::new(1024);
        let input = vec![1.0_f32; 1025 * 6];
        let pushed = ring.push_slice(&input, 6);
        assert_eq!(pushed % 6, 0, "partial 5.1 frame pushed: {pushed}");

        let mut out = vec![0.0_f32; 513];
        let popped = ring.pop_slice(&mut out, 6);
        assert_eq!(popped % 6, 0, "partial 5.1 frame popped: {popped}");
    }
}
