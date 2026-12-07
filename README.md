<div align="center">
  <img src="src-tauri/icons/128x128@2x.png" alt="Ciacco logo" width="96" height="96" />
  <h1>Ciacco</h1>
  <p><strong>A fast, local-first music player for Desktop and Android.</strong><br />
  Runs on Windows, macOS, Linux and Android.</p>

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
  </p>
</div>

<div align="center">
  <a href="docs/screenshots/ciacco-home.webp">
    <img src="docs/screenshots/ciacco-home.webp" alt="Ciacco home screen" />
  </a>
  <br />
  <sub>The home view, with artwork and accents read from the local library.</sub>
</div>

<div align="center">
  <a href="docs/screenshots/ciacco-now-playing.webp">
    <img src="docs/screenshots/ciacco-now-playing.webp" alt="Now Playing with synced lyrics" width="49%" />
  </a>
  <a href="docs/screenshots/ciacco-library.webp">
    <img src="docs/screenshots/ciacco-library.webp" alt="Album grid with a detail pane" width="49%" />
  </a>
  <br />
  <sub>Now Playing with synced lyrics, and the album grid with its detail pane.</sub>
</div>

## What it is

Ciacco plays the music you already have. It scans your folders into a local SQLite library, decodes with Symphonia, outputs through CPAL, and renders the interface with Svelte 5 inside a Tauri 2 shell. There is no account system and no cloud library. The app goes online for optional lookups (lyrics, artist info, AutoEQ profiles) and update checks.

Desktop and Android share the same Rust core. The interface adapts between a compact desktop layout and touch targets of at least 44 px on phones.

## Features

- **Playback:** FLAC, MP3, OGG, Opus, WAV, M4A, AAC and WMA. Gapless queue, configurable crossfade, ReplayGain (off, track, album), a Butterworth anti-aliasing filter when downsampling Hi-Res audio, and a soft limiter before the output.
- **DSP:** a 10-band EQ with presets, plus a separate parametric AutoEQ chain of up to 20 biquads. Search the AutoEq database or import a Wavelet/AutoEQ `.txt`, then adjust Bass Tuner, L/R balance and preamp.
- **Library:** single-pass SQLite snapshot, row-virtualized album, artist and genre grids, cover art cached on disk, and OKLCH accents derived from each cover.
- **Lyrics:** `.lrc` sidecar files and LRCLIB lookups, with synced highlighting that reacts to the low band.
- **LAN sync:** an opt-in HTTP server with QR pairing. Mirrors audio files, `.m3u8` playlists and play stats to Android over Wi-Fi, with resumable Range transfers. Choose Original (lossless) or Compacto Opus at 192 or 256 kbps.
- **Desktop and Android integration:** Windows SMTC, Linux MPRIS and macOS Now Playing; media keys, tray icon and Discord Rich Presence; an Android foreground MediaSession; signed in-app updates on desktop and APK updates on Android.
- **Themes:** pure-black AMOLED and light surfaces, eight presets (Ciacco, Zune, Naughty, Nord, Palenight, Sunset, Emerald, Rose Pine), and an optional 3-band bass bloom with Off, Subtle and Intense modes.

## Install

Download the asset for your platform from the [latest release](https://github.com/dbqp01/ciacco/releases/latest).

| Platform | Asset |
| --- | --- |
| Windows | `Ciacco_*_x64-setup.exe` or `Ciacco_*_x64_en-US.msi` |
| Android | `ciacco-android-arm64.apk` (arm64) |
| Linux | `*.AppImage` or `*.deb` |
| macOS | `*.dmg` (Apple silicon or Intel) |

Desktop builds install signed updates from `latest.json`. On Android, the app downloads the next APK and hands it to the system installer.

The interface is currently in Spanish.

## Sync to Android

1. On the desktop, open **Ajustes → Sincronización LAN** and start the server.
2. On Android, open the same panel and scan the QR code, or paste the URL and token.
3. Choose **Original (sin pérdida)** to mirror files as they are, or **Compacto Opus** to transcode to 192 or 256 kbps. Compact mode needs `ffmpeg` on the desktop.
4. Keep both devices on the same network. Transfers use HTTP Range, so an interrupted sync resumes from the last completed chunk.

The mirror includes playlists and the stats for plays, skips, likes and ratings. Files deleted on the desktop are removed from the app's managed mirror folder on the phone.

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
| LAN sync | Tokio HTTP Range server and client, SHA-256 manifests, QR pairing, ffmpeg transcode cache |
| Interface | Svelte 5 runes, TypeScript, Vite, `@tanstack/svelte-virtual`, `bits-ui`, `lucide-svelte` |
| Integrations | `souvlaki` (SMTC, MPRIS, Now Playing), tray icon, Discord Rich Presence, `tauri-plugin-updater` |

```
src/                          Svelte interface: views, components, store, pure TS tests
src-tauri/src/audio/          Decoder, resampler, EQ and AutoEQ, ring buffer, output
src-tauri/src/db/             Schema, indexer, settings, .m3u8 playlists
src-tauri/src/sync/           Manifest, LAN server, mirror client, transcode cache
src-tauri/src/integrations/   Lyrics, AutoEQ, accents, Discord, updater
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

## Upgrading from Dafhi

Ciacco migrates Dafhi data on first launch: the config and database folder (`<config>/Dafhi` to `<config>/Ciacco`), playlists (`<Music>/Dafhi/Playlists` to `<Music>/Ciacco/Playlists`), and browser session keys. The Android package ID stays `com.dbqp01.dafhi`, so signed Android installs update in place.

## Roadmap

The phase-by-phase plan and the known limits are in [ROADMAP.md](ROADMAP.md) (Spanish).

## License and credits

MIT. Ciacco is an independent implementation inspired by [Dopamine](https://github.com/digimezzo/dopamine); the Rust, Tauri and Svelte codebase is its own. The icon and brand mark were made for this project.
