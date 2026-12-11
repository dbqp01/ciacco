<div align="center">

<img src="src-tauri/icons/128x128@2x.png" alt="Ciacco" width="88" height="88" />

<h1>Ciacco</h1>

<p><strong>Your music. Your machine. No cloud.</strong></p>

<p>
  A local-first music player for desktop and Android.<br />
  Your PC keeps the library, your phone mirrors it over your own Wi-Fi,<br />
  and the lyrics are aligned on your own hardware.
</p>

<p>
  <a href="https://github.com/dbqp01/ciacco/releases/latest">
    <img src="https://img.shields.io/github/v/release/dbqp01/ciacco?style=flat-square&color=18181b&label=release" alt="Latest release" />
  </a>
  <a href="https://github.com/dbqp01/ciacco/releases">
    <img src="https://img.shields.io/github/downloads/dbqp01/ciacco/total?style=flat-square&color=18181b&label=downloads" alt="Downloads" />
  </a>
  <a href="LICENSE">
    <img src="https://img.shields.io/badge/license-MIT-18181b?style=flat-square" alt="MIT license" />
  </a>
  <img src="https://img.shields.io/badge/platforms-Windows%20%7C%20macOS%20%7C%20Linux%20%7C%20Android-18181b?style=flat-square" alt="Platforms" />
  <img src="https://img.shields.io/badge/stack-Rust%20%C2%B7%20Tauri%202%20%C2%B7%20Svelte%205-18181b?style=flat-square" alt="Stack" />
  <img src="https://img.shields.io/badge/lyrics-on--device-18181b?style=flat-square" alt="On-device lyrics" />
</p>

</div>

<div align="center">
  <a href="docs/screenshots/ciacco-home.webp">
    <img src="docs/screenshots/ciacco-home.webp" alt="Ciacco home view, tinted by the accent colour of the current cover" width="100%" />
  </a>
  <br />
  <sub>Home, dressed in the accent colour read from the current cover.</sub>
</div>

<br />

<div align="center">

Most players want your library in their cloud. Ciacco keeps it where it already lives: in your folders, on your machine, under your rules. The database is one SQLite file. The phone mirrors the PC over your own Wi-Fi — no account, no server to rent, no audio uploaded. With the network off, everything still works.

</div>

<br />

<div align="center">
  <a href="docs/screenshots/ciacco-now-playing.webp">
    <img src="docs/screenshots/ciacco-now-playing.webp" alt="Now Playing with synced lyrics" width="49%" />
  </a>
  <a href="docs/screenshots/ciacco-library.webp">
    <img src="docs/screenshots/ciacco-library.webp" alt="Album grid with a detail pane" width="49%" />
  </a>
  <br />
  <sub>Now Playing with word-timed lyrics, and the album grid with its detail pane.</sub>
</div>

---

## Why Ciacco

- **Your files stay yours.** Ciacco indexes the folders you already have. It does not import, rewrite or upload anything.
- **It works offline.** Library, playback, EQ, covers and lyrics live on the device. Network features are opt-in and only fetch what you ask for.
- **Small on purpose.** One Rust core, one SQLite file, portable `.m3u8` playlists and no background services to babysit.
- **Fast where it matters.** A single library snapshot feeds every view; album, artist and genre grids are virtualized by row.
- **From PC to pocket.** The desktop app is the source of truth. Android gets a complete mirror, including playlists and play stats, over the local network.

## Highlights

| | |
| --- | --- |
| **Library** | FLAC, MP3, OGG, WAV, M4A and AAC · SQLite index · cover cache · album, artist and genre grids · `.m3u8` playlists |
| **Sound** | Gapless queue · crossfade · ReplayGain · 10-band EQ · AutoEQ · Bass Tuner · ISO 226 loudness · soft limiter · Hi-Res downmix |
| **Lyrics** | `.lrc` and LRCLIB · **on-device wav2vec2 alignment** · optional Whisper lyric creation · word-by-word karaoke |
| **LAN sync** | QR pairing · nearby-PC discovery · resumable transfers · Original or Opus 192/256 · playlists and stats included |
| **Feel** | Eight themes plus AMOLED and light · accent from the cover · reactive bloom · wave progress bar · keyboard-first desktop |
| **Integration** | Windows SMTC, Linux MPRIS, macOS Now Playing · media keys · tray · Discord Rich Presence · signed updates |

## Local lyrics engine

Ciacco can align a lyric to the exact word, or write the lyric when the song does not have one — all on your machine, without Python or ffmpeg. This is the part that changed most in v4.

The core aligner is **wav2vec2**, a Spanish CTC model exported to ONNX and run through ONNX Runtime on the CPU. Because the lyric text is already known, it does not transcribe the song: it scores every character in the audio and finds the most likely frame for each word. That is what keeps repeated choruses and long outros in place.

| Level | Profile | What it does | First download |
| --- | --- | --- | --- |
| **Lite** | Mobile-class CPU | Aligns a lyric you already have. | ~380 MB |
| **Turbo** | Desktop, optional CUDA | Writes a missing lyric with Whisper turbo, then aligns it with wav2vec2. | ~1 GB |
| **Studio** | Desktop with an NVIDIA GPU (4 GB+) | Same, but writes with Whisper large-v3 for the cleanest text. | ~2–3 GB |
| **Smart** | Automatic | With an existing lyric it uses Lite; without one it picks Studio when the GPU allows, otherwise Turbo. | depends |

- **An existing LRC is never re-transcribed.** Its text, line breaks and word timings are the reference; only the timing model runs. Word-timed `.lrc` files are saved as enhanced LRC with per-word start and end tags.
- **Repair is a second alignment, not a second recognizer.** If too few words match, Ciacco replays the same text without trusting the `.lrc` line times, which rescues files with bad timestamps while preserving every word.
- **The local engine is Windows-only for now.** The rest of the app still runs on macOS, Linux and Android, where lyrics come from `.lrc` and LRCLIB.
- **No audio leaves the device.** Only the one-time model download touches the network.

## Sound

- **Formats:** FLAC, MP3, OGG, WAV, M4A and AAC, decoded with Symphonia.
- **Playback:** gapless queue, configurable crossfade, and precise seek across tracks.
- **Level:** ReplayGain per track or album, with a soft limiter applied after the master volume so EQ boosts keep their headroom.
- **DSP:** a 10-band EQ with presets, a separate parametric AutoEQ chain of up to 20 biquads, Bass Tuner, L/R balance and preamp. Search the AutoEq database or import a Wavelet/AutoEQ `.txt`.
- **Loudness:** ISO 226 low/high shelves restore the perceived balance at low volume instead of thinning out the mix.
- **Hi-Res:** a Butterworth anti-aliasing filter when downsampling to the output rate.
- **Output:** follows the system default device or a chosen endpoint, and reopens the stream when the device changes.

## Library

- **One pass:** the whole library is read from SQLite in a single snapshot at startup.
- **Fast grids:** album, artist and genre grids are virtualized by row — smooth with tens of thousands of tracks.
- **Your colours:** cover art is cached on disk, and the interface derives an OKLCH accent from every cover it shows.
- **Yours on disk:** playlists are portable `.m3u8` files, not rows in someone else's database.
- **Built to explore:** recent, most played, loved, ratings and play/skip counts are local from day one.

## LAN sync 2.0

Sync is designed to be paired once and then forgotten. The desktop serves a read-only HTTP server; Android mirrors the library over Wi-Fi.

1. On the desktop, open **Ajustes → Sincronización LAN** and start the server.
2. On Android, open the same panel, tap **Buscar PCs en la red** or scan the QR code. The pairing is stored, so you do not repeat it after a restart.
3. Choose **Original (lossless)** to copy files as they are, or **Compacto Opus** at 192 or 256 kbps. Compact mode needs `ffmpeg` on the desktop.
4. Keep both devices on the same network. Transfers use HTTP Range, so an interrupted sync resumes from the last completed chunk.

The mirror includes playlists and the stats for plays, skips, likes and ratings. Files deleted on the desktop are removed from the app's managed mirror folder on the phone. The protocol is LAN-only, read-only and version-checked; recent Android builds also request the local-network permission Android 17 requires.

## Feel

- **Themes:** pure-black AMOLED, a light surface and eight presets — Ciacco, Zune, Naughty, Nord, Palenight, Sunset, Emerald and Rose Pine.
- **Alive:** the progress bar is a wave that breathes with the music, and an optional 3-band bass bloom moves the interface with Off, Subtle and Intense modes.
- **Karaoke:** the active lyric line and the interface accent follow the song as it plays.
- **Desktop and Android:** one Rust core and an interface that adapts from a compact desktop layout to touch targets of at least 44 px.
- **By keyboard:** space to play, `Ctrl+K` to search, `F` for Now Playing, `L` for lyrics, `E` for the equalizer.

## Install

Download the asset for your platform from the [latest release](https://github.com/dbqp01/ciacco/releases/latest).

| Platform | Asset |
| --- | --- |
| Windows | `Ciacco_*_x64-setup.exe` or `Ciacco_*_x64_en-US.msi` |
| Android | `ciacco-android-arm64.apk` (arm64) |
| Linux | `*.AppImage`, `*.deb` or `*.rpm` |
| macOS | `*.dmg` (Apple silicon or Intel) |

Desktop builds install signed updates from `latest.json`. On Android, the app downloads the next APK and hands it to the system installer. The interface is currently in Spanish.

> The on-device lyrics engine needs Windows. macOS and Linux builds keep `.lrc` and LRCLIB lyrics but cannot run the local models.

## Keyboard shortcuts

| Action | Keys |
| --- | --- |
| Play or pause | `Space` |
| Next / previous track | `Ctrl+→` / `Ctrl+←` |
| Seek 10 seconds | `Shift+→` / `Shift+←` |
| Mute | `M` |
| Now Playing | `F` |
| Lyrics | `L` |
| Equalizer | `E` |
| Library search | `Ctrl+K` |
| Shortcut overlay | `?` |
| Close panel or Now Playing | `Esc` |

On macOS, use `⌘` wherever the table says `Ctrl`.

## How it is built

| Layer | Stack |
| --- | --- |
| Shell and installers | Tauri 2 (Windows, macOS, Linux, Android) |
| Audio and DSP | Rust, Symphonia, CPAL, biquad EQ and AutoEQ, Butterworth resampling |
| Library | SQLite (`rusqlite`), `lofty` metadata, portable `.m3u8` playlists, JPEG cover cache |
| Lyrics | Rust, wav2vec2 int8 through ONNX Runtime, whisper.cpp, enhanced LRC |
| LAN sync | Tokio HTTP Range server and client, SHA-256 manifests, mDNS discovery, QR pairing, ffmpeg transcode cache |
| Interface | Svelte 5 runes, TypeScript, Vite, `@tanstack/svelte-virtual`, `bits-ui`, `lucide-svelte` |
| Integrations | `souvlaki` (SMTC, MPRIS, Now Playing), tray icon, Discord Rich Presence, `tauri-plugin-updater` |

```
src/                          Svelte interface: views, components, store, pure TS tests
src-tauri/src/audio/          Decoder, resampler, EQ/AutoEQ/loudness, ring buffer, output
src-tauri/src/db/             Schema, indexer, settings, .m3u8 playlists
src-tauri/src/integrations/   Lyrics engine, AutoEQ, accents, Discord, updater
src-tauri/src/sync/           Manifest, LAN server, mirror client, discovery, pairing
scripts/lyrics/               Alignment prototypes and benchmark tools
.github/workflows/            Desktop installers and signed Android APK
```

## Build from source

Requirements: Node.js 20+, a stable Rust toolchain, and the [Tauri 2 platform dependencies](https://v2.tauri.app/start/prerequisites/) for your OS. Android builds also need the Android SDK and NDK; the repository builds them in GitHub Actions.

```bash
git clone https://github.com/dbqp01/ciacco.git
cd ciacco
npm install
npm run tauri dev
```

Checks and release builds:

```bash
npm run check          # svelte-check
npm test               # queue, playlist, sleep timer and playback tests
cargo test --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check

npm run tauri build    # installers in src-tauri/target/release/bundle
```

The local lyrics benchmark runs against a real track and an optional reference `.lrc`:

```bash
cargo run --manifest-path src-tauri/Cargo.toml --example align_bench --release -- \
  <audio> <reference.lrc|-> <lite|basic|medium|auto> <out.lrc>
```

## Privacy

Ciacco has no accounts, telemetry or cloud database. It only reaches the network for features you enable: LRCLIB lyrics, artist biographies, Discord presence, update checks and LAN sync. The local lyrics models download once and then run offline.

## Upgrading from Dafhi

Ciacco migrates Dafhi data on first launch: the config and database folder (`<config>/Dafhi` to `<config>/Ciacco`), playlists (`<Music>/Dafhi/Playlists` to `<Music>/Ciacco/Playlists`), and browser session keys. The Android package ID stays `com.dbqp01.dafhi`, so signed Android installs update in place.

## Roadmap

The phase-by-phase plan and the known limits are in [ROADMAP.md](ROADMAP.md) (Spanish).

## License and credits

MIT. Ciacco is an independent implementation inspired by [Dopamine](https://github.com/digimezzo/dopamine); the Rust, Tauri and Svelte codebase is its own. The icon and brand mark were made for this project.

<div align="center">
  <br />
  <sub>Made for people who still own their music.</sub>
</div>
