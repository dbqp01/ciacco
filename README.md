<div align="center">
  <img src="src-tauri/icons/128x128@2x.png" alt="Ciacco" width="96" height="96" />
  <h1>Ciacco</h1>
  <p><strong>Lightweight, native local audio player for Desktop and Android.</strong><br/>Built with Rust, Tauri 2, and Svelte 5 — fast, low-memory, and designed around your own library.</p>

  <p>
    <a href="https://github.com/dbqp01/ciacco/releases/latest">
      <img src="https://img.shields.io/github/v/release/dbqp01/ciacco?style=flat-square&color=18181b&label=Release" alt="Latest Release" />
    </a>
    <a href="LICENSE">
      <img src="https://img.shields.io/badge/License-MIT-18181b?style=flat-square" alt="MIT License" />
    </a>
    <img src="https://img.shields.io/badge/Platforms-Windows%20%7C%20macOS%20%7C%20Linux%20%7C%20Android-18181b?style=flat-square" alt="Supported Platforms" />
    <img src="https://img.shields.io/badge/Stack-Tauri%202%20%C2%B7%20Rust%20%C2%B7%20Svelte%205-18181b?style=flat-square" alt="Stack" />
  </p>
</div>

---

## Highlights

- **Native Rust Audio Engine** — Gapless playback and configurable crossfade powered by `symphonia` and `cpal`, with ReplayGain support (`Off / Track / Album`), Hi-Res anti-aliasing resampler, and lock-free level metering.
- **Wavelet-Style DSP & AutoEQ** — 10-band manual EQ alongside a separate up-to-20-biquad parametric AutoEQ chain (online `jaakkopasanen/AutoEq` search + `.txt` import), Bass Tuner, L/R balance, preamp, and soft limiter.
- **PC → Mobile LAN Sync** — Opt-in local HTTP server with QR pairing and resumable `Range` transfers. Mirrors your audio library, portable `.m3u8` playlists, and listening stats (`playCount`, `skipCount`, `love`, `rating`) in **Original** (lossless) or **Compact Opus** (`192` / `256 kbps` via `ffmpeg`) modes.
- **AMOLED Immersion & Synced Lyrics** — Pure black & light presets, cover-derived OKLCH accents, 3-band bass-reactive ambient bloom (**Off / Subtle / Intense**, honoring `prefers-reduced-motion` and background suspension), and `.lrc` / LRCLIB synced lyrics.
- **Portable `.m3u8` Playlists & Fast Library** — Single-pass SQLite snapshot loading, virtualized album/artist/genre/track grids, and atomic `.m3u8` playlist persistence on disk.
- **System Integrations & In-App Updates** — OS media controls (Windows SMTC, Linux MPRIS, macOS Now Playing, Android foreground MediaSession), tray icon, Discord Rich Presence, and signed in-app updates (Desktop `latest.json` + Android APK).

---

## Architecture

| Layer | Technology |
| --- | --- |
| **Shell & Packaging** | Tauri 2 (Windows, macOS, Linux, Android) |
| **Audio & DSP** | Rust, `symphonia`, `cpal`, biquad EQ / AutoEQ, Butterworth anti-aliasing |
| **Storage & Indexing** | SQLite (`rusqlite`), `lofty` metadata parser, on-disk `.m3u8` playlists, JPEG cover cache |
| **LAN Sync & Integrations** | `tokio` HTTP Range server/client, `sha2`, `qrcode`, `reqwest`, `discord-rich-presence`, `souvlaki` |
| **Frontend** | Svelte 5 (Runes), TypeScript, Vite, `@tanstack/svelte-virtual`, `bits-ui`, `lucide-svelte` |

---

## Development

### Prerequisites

- **Node.js** 20+
- **Rust** stable toolchain
- **Tauri 2 platform dependencies** (e.g., WebView2 & MSVC Build Tools on Windows; WebKitGTK & `libasound2-dev` on Linux)
- *(Optional)* `ffmpeg` in `PATH` on Desktop when using **Compact Opus** LAN Sync profiles

### Commands

```bash
# Install frontend dependencies
npm install

# Run desktop app in development mode
npm run tauri dev

# Type-check, run JS unit tests, and build frontend
npm run check
npm test
npm run build

# Run Rust tests and Clippy lints
cargo test --manifest-path src-tauri/Cargo.toml
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings

# Build production desktop installers
npm run tauri build
```

Production binaries and installers are written to `src-tauri/target/release/` and `src-tauri/target/release/bundle/`.

---

## Upgrading from Dafhi

Ciacco automatically migrates legacy **Dafhi** config/database directories (`<config>/Dafhi` → `<config>/Ciacco`), playlists (`<Music>/Dafhi/Playlists` → `<Music>/Ciacco/Playlists`), and frontend session keys on first launch, and preserves the Android package ID (`com.dbqp01.dafhi`) so existing signed Android installs update cleanly in place.

---

## License

Licensed under the [MIT](LICENSE) License. Inspired in spirit by [Dopamine](https://github.com/digimezzo/dopamine) with an independent Rust, Tauri 2, and Svelte 5 codebase.
