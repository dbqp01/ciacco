/// Generation guard for asynchronous library queries.
///
/// Starting a new query or invalidating during a library change rejects late
/// answers from an earlier request, even when the same query text returns.
#[derive(Debug, Default)]
pub struct LibraryRequestTracker {
    generation: u64,
    active: bool,
}

impl LibraryRequestTracker {
    pub fn begin(&mut self) -> u64 {
        self.generation = self.generation.wrapping_add(1);
        self.active = true;
        self.generation
    }

    pub fn current(&self) -> Option<u64> {
        self.active.then_some(self.generation)
    }

    pub fn is_current(&self, generation: u64) -> bool {
        self.active && generation == self.generation
    }

    /// Accepts a response once; a duplicate or superseded response is rejected.
    pub fn accept(&mut self, generation: u64) -> bool {
        if !self.is_current(generation) {
            return false;
        }
        self.active = false;
        true
    }

    pub fn cancel(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        self.active = false;
    }
}
