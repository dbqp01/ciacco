---
name: release
description: Publica una release de Dopamine v2 (bump en 3 archivos, build Windows, tag v* que dispara el APK Android). Usar cuando se pida release, bump o publicar versión.
---

# Release Dopamine v2

Precondición: rama `master`, árbol limpio, `npm run check` y `cargo test --manifest-path src-tauri/Cargo.toml` en verde.

1. Bump `X.Y.Z` idéntico en `package.json`, `src-tauri/Cargo.toml` y `src-tauri/tauri.conf.json`.
2. `npm install --package-lock-only` y `cargo check --manifest-path src-tauri/Cargo.toml` para refrescar lockfiles.
3. `node "$CLAUDE_PROJECT_DIR/.claude/skills/release/check-versions.mjs"` — aborta si los 3 archivos difieren.
4. `npm run tauri build` (exe + NSIS + MSI; nunca `cargo tauri`).
5. Commit `chore(release): bump version to X.Y.Z` y push al remoto `v2`: `git push v2 master`.
6. `gh release create vX.Y.Z -R dbqp01/dopamine-v2 --target master --generate-notes` — el tag dispara `android-apk.yml`, que adjunta el APK aarch64 debug (~8 min). Añadir los artefactos de Windows si toca.
7. Verificar: `gh run list -R dbqp01/dopamine-v2 --workflow android-apk.yml` y `gh release view vX.Y.Z -R dbqp01/dopamine-v2`.

`origin` es el upstream digimezzo/dopamine: sin `-R`, `gh` crea release y tag en el repo equivocado.
