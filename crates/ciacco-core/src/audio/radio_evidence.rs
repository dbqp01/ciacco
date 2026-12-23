//! Local session receipt from PCM handed to WASAPI, not UI position or decode progress.
use std::sync::atomic::{AtomicU64, Ordering};

use crate::contracts::QueueItem;

const FRAME_BITS: u32 = 40;
const FRAME_MASK: u64 = (1 << FRAME_BITS) - 1;
const ENABLED: u64 = 1 << FRAME_BITS;
const GENERATION: u64 = ENABLED << 1;

#[derive(Default)]
pub(super) struct RenderCounter(AtomicU64);

#[derive(Clone, Copy)]
pub(super) struct Cursor(u64);

impl Cursor {
    fn generation(self) -> u64 {
        self.0 & !(GENERATION - 1)
    }

    fn frames(self) -> u64 {
        self.0 & FRAME_MASK
    }
}

impl RenderCounter {
    /// Only the transport worker starts a generation, while output is quiescent.
    pub(super) fn begin(&self) -> Option<Cursor> {
        let value = (self.0.load(Ordering::Relaxed) & !(GENERATION - 1)).checked_add(GENERATION)?;
        let cursor = Cursor(value | ENABLED);
        self.0.store(cursor.0, Ordering::Release);
        Some(cursor)
    }

    pub(super) fn invalidate(&self) {
        self.0.fetch_and(!ENABLED, Ordering::AcqRel);
    }

    pub(super) fn cursor(&self) -> Option<Cursor> {
        let value = self.0.load(Ordering::Acquire);
        (value & ENABLED != 0).then_some(Cursor(value))
    }

    /// Runs at the *next* output callback. WASAPI has released the previous
    /// buffer successfully; its render loop ends on error before another call.
    pub(super) fn acknowledge(&self, start: Cursor, popped: u64) {
        let Some(end) = start
            .frames()
            .checked_add(popped)
            .filter(|n| *n <= FRAME_MASK)
        else {
            self.invalidate();
            return;
        };
        let _ = self.0.compare_exchange(
            start.0,
            start.generation() | ENABLED | end,
            Ordering::AcqRel,
            Ordering::Relaxed,
        );
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RadioSignal {
    Completed,
    QuickSkip,
}

#[derive(Clone, Copy)]
pub(crate) struct RadioSkip(u64);

pub(crate) struct RadioPlayback {
    pub(crate) row: QueueItem,
    pub(crate) manual_skip: Option<RadioSkip>,
}

#[derive(Clone, Copy)]
pub(super) struct SourceEnd {
    pub(super) frames: u64,
    pub(super) rate: u32,
}

struct Attempt {
    id: u64,
    row: QueueItem,
    generation: u64,
    start: u64,
}

impl Attempt {
    fn frames(&self, cursor: Option<Cursor>) -> Option<u64> {
        let cursor = cursor.filter(|cursor| cursor.generation() == self.generation)?;
        cursor.frames().checked_sub(self.start)
    }
}

#[derive(Default)]
pub(super) struct Attempts {
    serial: u64,
    current: Option<Attempt>,
    outgoing: Option<(Attempt, SourceEnd, u64)>,
}

impl Attempts {
    pub(super) fn invalidate(&mut self, render: &RenderCounter) {
        render.invalidate();
        self.current = None;
        self.outgoing = None;
    }

    pub(super) fn start(&mut self, render: &RenderCounter, row: QueueItem) {
        if let Some(cursor) = render.begin() {
            self.set_current(row, cursor.generation(), 0);
        }
    }

    fn set_current(&mut self, row: QueueItem, generation: u64, start: u64) {
        self.current = None;
        if let Some(serial) = self.serial.checked_add(1) {
            self.serial = serial;
            self.current = Some(Attempt {
                id: serial,
                row,
                generation,
                start,
            });
        }
    }

    /// Freeze the previous attempt's exact final unmixed frame. A callback can
    /// deliver both A and B; no rendered B frame may be credited to A.
    pub(super) fn gapless(
        &mut self,
        render: &RenderCounter,
        next: Option<QueueItem>,
        end: Option<SourceEnd>,
        written: u64,
    ) {
        let Some(prior) = self.current.take() else {
            return;
        };
        let Some(boundary) = prior
            .start
            .checked_add(written)
            .filter(|cut| *cut <= FRAME_MASK)
        else {
            return;
        };
        let generation = prior.generation;
        if let Some(end) = end {
            self.outgoing = Some((prior, end, written));
        }
        if render
            .cursor()
            .is_some_and(|cursor| cursor.generation() == generation)
        {
            if let Some(row) = next {
                self.set_current(row, generation, boundary);
            }
        }
    }

    pub(super) fn settle_gapless(
        &mut self,
        render: &RenderCounter,
        rate: u32,
    ) -> Option<QueueItem> {
        let (prior, _, written) = self.outgoing.as_ref()?;
        if prior.frames(render.cursor())? < *written {
            return None;
        }
        let (prior, source, written) = self.outgoing.take()?;
        completed(written, source, rate).then_some(prior.row)
    }

    pub(super) fn finish(
        &mut self,
        render: &RenderCounter,
        end: Option<SourceEnd>,
        written: u64,
        rate: u32,
    ) -> Option<QueueItem> {
        let prior = self.current.take()?;
        let delivered = prior.frames(render.cursor())?.min(written);
        completed(delivered, end?, rate).then_some(prior.row)
    }

    pub(super) fn quick_skip_at_click(
        &self,
        render: &RenderCounter,
        entry_id: &str,
        written: u64,
        rate: u32,
    ) -> Option<RadioSkip> {
        let prior = self
            .current
            .as_ref()
            .filter(|prior| prior.row.entry_id == entry_id)?;
        // Include queued-but-unconfirmed audio as an upper bound. A lower
        // bound alone could turn an actual >=20s play into a false quick skip.
        if prior.frames(render.cursor())? == 0 || written >= u64::from(rate) * 20 {
            return None;
        }
        Some(RadioSkip(prior.id))
    }

    pub(super) fn replaced(&self, render: &RenderCounter, token: RadioSkip) -> Option<QueueItem> {
        let prior = self.current.as_ref().filter(|prior| prior.id == token.0)?;
        prior.frames(render.cursor())?;
        Some(prior.row.clone())
    }
}

fn completed(delivered: u64, source: SourceEnd, output_rate: u32) -> bool {
    source.frames > 0
        && source.rate != 0
        && output_rate != 0
        && u128::from(delivered) * u128::from(source.rate) * 5
            > u128::from(source.frames) * u128::from(output_rate) * 4
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(id: &str) -> QueueItem {
        QueueItem {
            entry_id: id.into(),
            ..QueueItem::from(&crate::models::Track::default())
        }
    }

    fn ack(render: &RenderCounter, frames: u64) {
        render.acknowledge(render.cursor().unwrap(), frames);
    }

    #[test]
    fn actual_confirmed_prefix_must_exceed_80_percent_with_proven_end() {
        let render = RenderCounter::default();
        let mut attempts = Attempts::default();
        let end = SourceEnd {
            frames: 1000,
            rate: 100,
        };
        for (n, proof, expected) in [
            (800, Some(end), false),
            (801, Some(end), true),
            (950, None, false),
        ] {
            attempts.start(&render, row("a"));
            ack(&render, n);
            assert_eq!(
                attempts.finish(&render, proof, 1000, 100).is_some(),
                expected
            );
            assert!(attempts.finish(&render, proof, 1000, 100).is_none());
        }
    }

    #[test]
    fn callback_staged_before_reset_cannot_credit_new_attempt() {
        let render = RenderCounter::default();
        let mut attempts = Attempts::default();
        assert!(render.cursor().is_none());
        attempts.start(&render, row("a"));
        let stale = render.cursor().unwrap();
        attempts.invalidate(&render);
        attempts.start(&render, row("b"));
        render.acknowledge(stale, 999);
        assert_eq!(render.cursor().unwrap().frames(), 0);
        render.invalidate();
        assert!(render.cursor().is_none());
    }

    #[test]
    fn gapless_split_does_not_credit_successors_frames_to_prior_track() {
        let render = RenderCounter::default();
        let mut attempts = Attempts::default();
        let end = SourceEnd {
            frames: 100,
            rate: 100,
        };
        attempts.start(&render, row("a"));
        ack(&render, 70);
        attempts.gapless(&render, Some(row("b")), Some(end), 100);
        assert!(attempts.settle_gapless(&render, 100).is_none());
        ack(&render, 50);
        assert_eq!(attempts.settle_gapless(&render, 100).unwrap().entry_id, "a");
        assert!(attempts.settle_gapless(&render, 100).is_none());
        assert!(attempts.finish(&render, Some(end), 100, 100).is_none());
    }

    #[test]
    fn manual_skip_requires_real_frames_and_successful_replacement_of_same_attempt() {
        let render = RenderCounter::default();
        let mut attempts = Attempts::default();
        attempts.start(&render, row("a"));
        assert!(attempts.quick_skip_at_click(&render, "a", 5, 100).is_none());
        ack(&render, 100);
        assert!(attempts
            .quick_skip_at_click(&render, "a", 2000, 100)
            .is_none());
        assert!(attempts
            .quick_skip_at_click(&render, "b", 1999, 100)
            .is_none());
        let token = attempts
            .quick_skip_at_click(&render, "a", 1999, 100)
            .unwrap();
        assert_eq!(attempts.replaced(&render, token).unwrap().entry_id, "a");
        attempts.invalidate(&render);
        attempts.start(&render, row("a"));
        assert!(attempts.replaced(&render, token).is_none());
    }
}
