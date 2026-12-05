![Dafhi](src-tauri/icons/128x128@2x.png)

# Dafhi

**Dafhi** is a lightweight, native desktop audio player built with **Tauri 2**, **Rust**, and **Svelte 5**. It is inspired by the original [Dopamine](https://github.com/digimezzo/dopamine) player but is an independent implementation.

## Stack

- **Desktop Shell & Backend:** Tauri 2 + Rust
- **Audio Engine:** Native Rust playback powered by `symphonia` (decoding), `cpal` (low-latency output), and `rustfft` (real-time spectrum/DSP)
- **Library & Metadata:** SQLite (`rusqlite`) + `lofty` tag reader + fast cover art caching
- **Frontend:** Svelte 5, TypeScript, Vite, `@tanstack/svelte-virtual`, `bits-ui`, and `lucide-svelte`

## Features

- **Native Audio Playback:** Gapless-ready decoding for FLAC, MP3, OGG, WAV, AAC/M4A, ALAC, and more with persisted volume and gain safety bounds.
- **10-Band Equalizer & Crossfade:** Built-in biquad 10-band EQ with presets and configurable track crossfade.
- **Fast Virtualized Library:** Smooth browsing across Tracks, Albums, Artists, Genres, Folders, Playlists, and a curated **Home** view with listening stats.
- **Themes & Visual Polish:** Light/dark themes in the spirit of classic desktop players, OKLCH accent presets, cover-art color extraction, and GPU-accelerated animations.
- **System Integrations:** Native OS media controls (SMTC / MPRIS / Now Playing via `souvlaki`), system tray integration, Discord Rich Presence, and lyrics support.

## Development & Build

### Prerequisites

- [Node.js](https://nodejs.org/) 20+
- [Rust](https://rustup.rs/) (stable toolchain)
- Platform Tauri 2 prerequisites (on Windows: WebView2 and MSVC Build Tools)

### Commands

```bash
# Install frontend dependencies
npm install

# Run in development mode (Vite + Tauri)
npm run tauri dev

# Type-check Svelte & TypeScript
npm run check

# Build production desktop executable & installers
npm run tauri build
```

Production binaries and installers are output to `src-tauri/target/release/` and `src-tauri/target/release/bundle/`.

## Credits

- Inspired by the original [Dopamine](https://github.com/digimezzo/dopamine) by **Digimezzo**.
- Dafhi icon designed for this project.

## License

Licensed under the [MIT](LICENSE) license.
