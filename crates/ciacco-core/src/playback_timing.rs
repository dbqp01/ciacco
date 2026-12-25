//! Opt-in diagnostics for remote playback. Only fixed stage names and elapsed
//! durations leave this module; never track metadata, URLs or credentials.
use std::sync::OnceLock;
use std::time::Instant;

type Sink = fn(&'static str, u64);
static SINK: OnceLock<Sink> = OnceLock::new();

/// A shell can route diagnostics to its own platform log without introducing
/// platform dependencies or modifying core playback contracts.
#[doc(hidden)]
pub fn install_sink(sink: Sink) {
    let _ = SINK.set(sink);
}

#[doc(hidden)]
pub fn start() -> Option<Instant> {
    (SINK.get().is_some()
        || std::env::var_os("CIACCO_QA_PLAY_TIMING").is_some_and(|value| value == "1"))
    .then(Instant::now)
}

#[doc(hidden)]
pub fn mark(start: Option<Instant>, stage: &'static str) {
    if let Some(start) = start {
        let elapsed_ms = start.elapsed().as_millis() as u64;
        if let Some(sink) = SINK.get() {
            sink(stage, elapsed_ms);
        } else {
            eprintln!("CIACCO_PLAY_TIMING stage={stage} elapsed_ms={elapsed_ms}");
        }
    }
}
