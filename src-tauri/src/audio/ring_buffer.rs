//! Lock-free, zero-allocation ring buffers for real-time audio transfer and FFT capture.
//!
//! Implemented using atomic `u32` sample slots (`f32::to_bits` / `f32::from_bits`)
//! so the audio output callback never allocates and never blocks on a mutex.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

/// Single-Producer Single-Consumer (SPSC) lock-free ring buffer for interleaved `f32` PCM samples.
pub struct PcmRingBuffer {
    buf: Box<[AtomicU32]>,
    capacity: usize,
    mask: usize,
    read_pos: AtomicUsize,
    write_pos: AtomicUsize,
    flush_pending: AtomicBool,
    flush_target: AtomicUsize,
}

impl PcmRingBuffer {
    /// Creates a new ring buffer. `capacity` is rounded up to the next power of two (min 1024).
    pub fn new(capacity: usize) -> Self {
        let cap = capacity.max(1024).next_power_of_two();
        let buf = (0..cap).map(|_| AtomicU32::new(0)).collect::<Vec<_>>().into_boxed_slice();
        Self {
            buf,
            capacity: cap,
            mask: cap - 1,
            read_pos: AtomicUsize::new(0),
            write_pos: AtomicUsize::new(0),
            flush_pending: AtomicBool::new(false),
            flush_target: AtomicUsize::new(0),
        }
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Number of samples currently available to read.
    pub fn available_read(&self) -> usize {
        let write = self.write_pos.load(Ordering::Acquire);
        let read = self.read_pos.load(Ordering::Acquire);
        write.wrapping_sub(read)
    }

    /// Number of samples that can currently be pushed without overwriting unread data.
    pub fn available_write(&self) -> usize {
        self.capacity.saturating_sub(self.available_read())
    }

    /// Producer side: pushes as many samples from `samples` as fit. Returns count pushed.
    pub fn push_slice(&self, samples: &[f32]) -> usize {
        let write = self.write_pos.load(Ordering::Relaxed);
        let read = self.read_pos.load(Ordering::Acquire);
        let used = write.wrapping_sub(read);
        let free = self.capacity.saturating_sub(used);
        let to_write = samples.len().min(free);

        for (i, &sample) in samples[..to_write].iter().enumerate() {
            let idx = write.wrapping_add(i) & self.mask;
            self.buf[idx].store(sample.to_bits(), Ordering::Relaxed);
        }

        self.write_pos
            .store(write.wrapping_add(to_write), Ordering::Release);
        to_write
    }

    /// Consumer side (real-time audio callback): pops up to `out.len()` samples into `out`.
    /// Never allocates, never locks.
    pub fn pop_slice(&self, out: &mut [f32]) -> usize {
        let mut read = self.read_pos.load(Ordering::Relaxed);

        if self.flush_pending.swap(false, Ordering::AcqRel) {
            read = self.flush_target.load(Ordering::Acquire);
            self.read_pos.store(read, Ordering::Release);
        }

        let write = self.write_pos.load(Ordering::Acquire);
        let available = write.wrapping_sub(read);
        let to_read = out.len().min(available);

        for (i, slot) in out[..to_read].iter_mut().enumerate() {
            let idx = read.wrapping_add(i) & self.mask;
            *slot = f32::from_bits(self.buf[idx].load(Ordering::Relaxed));
        }

        self.read_pos
            .store(read.wrapping_add(to_read), Ordering::Release);
        to_read
    }

    /// Requests the consumer to discard all currently buffered samples up to the current write cursor.
    /// If `consumer_active` is false (no output stream running), clears immediately.
    pub fn request_flush(&self, consumer_active: bool) {
        let write = self.write_pos.load(Ordering::Acquire);
        if consumer_active {
            self.flush_target.store(write, Ordering::Release);
            self.flush_pending.store(true, Ordering::Release);
        } else {
            self.flush_pending.store(false, Ordering::Release);
            self.read_pos.store(write, Ordering::Release);
        }
    }
}
