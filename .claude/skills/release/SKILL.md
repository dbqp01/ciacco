---
name: release
description: Publica una release de Dafhi (bump en 3 archivos, build Windows, tag v* que dispara el APK Android). Usar cuando se pida release, bump o publicar versión.
---

# Release Dafhi

Precondición: rama `master`, árbol limpio, `npm run check` y `cargo test --manifest-path src-tauri/Cargo.toml` en verde.

1. Bump `X.Y.Z` idéntico en `package.json`, `src-tauri/Cargo.toml` y `src-tauri/tauri.conf.json`.
2. `npm install --package-lock-only` y `cargo check --manifest-path src-tauri/Cargo.toml` para refrescar lockfiles.
3. `node "$CLAUDE_PROJECT_DIR/.claude/skills/release/check-versions.mjs"` — aborta si los 3 archivos difieren.
4. `npm run tauri build` (exe + NSIS + MSI; nunca `cargo tauri`).
5. Commit `chore(release): bump version to X.Y.Z` y push al remoto `v2`: `git push v2 master`.
6. `gh release create vX.Y.Z -R dbqp01/dafhi --target master --generate-notes` — el tag dispara `android-apk.yml`, que adjunta el APK aarch64 debug (~8 min). Añadir los artefactos de Windows si toca.
7. Verificar: `gh run list -R dbqp01/dafhi --workflow android-apk.yml` y `gh release view vX.Y.Z -R dbqp01/dafhi`.

`origin` es el upstream, no el repo de publicación: sin `-R`, `gh` crea release y tag en el repo equivocado.

Firma Android: el secret `ANDROID_DEBUG_KEYSTORE_BASE64` restaura la clave estable en CI; sin él cada build firma con una clave nueva y Android exige desinstalar antes de actualizar. Si hay que rotarla, generar un PKCS12 con alias `androiddebugkey` y contraseña `android`, y subir su base64 al secret.
