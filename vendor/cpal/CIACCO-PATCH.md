# Ciacco downstream fix for CPAL 0.15.3

Source: unmodified CPAL 0.15.3 crate from crates.io, Apache-2.0 (see LICENSE),
with the Ciacco change below in `src/host/wasapi/device.rs`.

Windows device enumeration now creates and releases its COM enumerator on
the calling thread, instead of reusing the first thread's COM apartment
after that thread exits. CPAL issue:
https://github.com/RustAudio/cpal/issues/1302

Ciacco polls the default endpoint every two seconds on its watchdog.
Each lookup creates one enumerator, not an object on the audio callback.
Remove this patch when upgrading to a CPAL release that fixes the lifetime.
