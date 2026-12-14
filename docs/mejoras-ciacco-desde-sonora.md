# Funciones y mejoras aplicables a Ciacco a partir de Sonora

> [!NOTE]
> **Backlog candidato, no comprometido ni estado actual.** Sirve para priorizar ideas
> compatibles con MIT; lo verificado vive en `docs/checklist-producto-1.0.md`.

Fecha: 2026-12-13  
Fuentes analizadas: `docs/informe-sonora-0.53.md`, repositorio oficial [`sonorahq/sonora`](https://github.com/sonorahq/sonora) (rama `main`) y estado actual de Ciacco v5 (`docs/checklist-producto-1.0.md`, `docs/sesiones-y-resonancia.md`, `crates/ciacco-core`, `cli`).

> [!IMPORTANT]
> **Alcance y exclusiones explícitas:** este documento es un análisis independiente orientado exclusivamente a **qué funciones y mejoras conviene incorporar o reforzar en Ciacco**. Quedan fuera de alcance de forma explícita:
> 1. Añadir más fallbacks de fuentes/metadatos/streaming.
> 2. Añadir nuevos proveedores o fuentes de letras online (Ciacco mantiene su pipeline actual basado en `.lrc` local, LRCLIB y alineado local ONNX).
> 3. Reutilizar código de Sonora (licencia GPL-3.0-or-later / servidor AGPL-3.0) o dependencias GPL (`kakasi`, `ytmusic-rs`, `rustypipe`). Todas las propuestas se plantean como diseño propio compatible con la licencia MIT de Ciacco.

---

## 1. Audio y cadena HiFi

Ciacco v5 ya cuenta en `crates/ciacco-core/src/audio` con decodificación sobre `symphonia` (`all`), salida vía `cpal`, EQ paramétrico de hasta 32 bandas + AutoEQ, compresión multibanda, ReplayGain y compensación ISO 226. Sobre esa base, el contraste con Sonora (`crates/sound`) revela cuatro mejoras concretas de alto valor:

### 1.1 Salida exclusiva y ajuste de frecuencia por pista
- **Qué falta hoy:** `crates/ciacco-core/src/audio/mod.rs` abre `cpal` en modo compartido con una tasa fija (`DEFAULT_SAMPLE_RATE = 48_000`), lo que obliga a remuestrear pistas de 44,1 kHz o alta resolución (96/192 kHz) a través del mezclador del sistema.
- **Mejora:** añadir en Windows soporte de **WASAPI exclusivo** (y modo exclusivo/`hog` si en el futuro se soporta macOS) junto a la opción **"Ajustar frecuencia de salida a la pista"** (*match track rate*), reabriendo el dispositivo cuando cambia el *sample rate* origen.

### 1.2 Indicador transparente de ruta de señal (*bit-perfect* / DSP activo)
- **Ventaja diferencial:** Sonora tiene abierto este hueco (issue #1607). Ciacco puede superarlo exponiendo en `PlayerSnapshot` y en la vista *Now Playing* un indicador real de la cadena: códec/formato origen, bits/frecuencia origen, frecuencia de salida real, estado de exclusividad y si el audio pasa **bit-perfect** o modificado por EQ/ReplayGain/ISO 226/crossfade.

### 1.3 Recorte de *priming samples* en MP4/AAC (`elst` box)
- **Hallazgo en Sonora (`crates/sound/src/trim.rs`):** los codificadores AAC añaden muestras iniciales de relleno (*encoder delay / priming*) y duración exacta declaradas en el átomo `edts -> elst` del contenedor MP4 (`mvhd` / `mdhd` timescales).
- **Mejora en `SymphoniaDecoder`:** parsear el átomo `elst` al abrir archivos `.m4a`/`.mp4`/AAC para descartar las muestras de *priming* al inicio y cortar exactamente al final musical. Esto hace que el **gapless** y el **crossfade** de Ciacco sean precisos también en bibliotecas AAC, no solo en FLAC/WAV.

### 1.4 Normalización por LUFS integrado
- **Qué falta hoy:** Ciacco soporta ReplayGain (`track`/`album`/`off`), pero muchas bibliotecas no llevan etiquetas `REPLAYGAIN_*` calculadas.
- **Mejora:** incorporar medición/objetivo de sonoridad a **−14 LUFS** (con *ceiling* de pico seguro para evitar *clipping*) como fallback automático cuando la pista no tiene tags ReplayGain, aprovechando que `ciacco-core` ya realiza análisis de audio en segundo plano.

---

## 2. Biblioteca local y metadatos

El indexador de Ciacco (`crates/ciacco-core/src/db/indexer.rs`) ya es incremental, paralelo con `walkdir` + `lofty`, evita decodificar portadas innecesariamente y separa portadas por `album_key`. Se pueden añadir mejoras sustanciales sin tocar fuentes online:

### 2.1 Escaneo en 3 niveles y detección de almacenamiento en red
- **Hallazgo en Sonora (`crates/local/src/README.md`):** distingue tres modos reales de trabajo:
  1. *Escaneo rápido* (arranque): solo consulta el `mtime` de cada carpeta indexada y ni siquiera abre ni hace `stat` de los archivos si la carpeta no cambió.
  2. *Actualización de metadatos*: hace `stat` de archivos y solo relee tags si cambió tamaño o fecha.
  3. *Reescaneo completo*: relee todas las etiquetas.
- **Protección de red/NAS:** cuando una carpeta configurada está en una unidad de red/SMB, un `stat` por archivo introduce un *round-trip* por fichero; en esas rutas conviene aplicar *escaneo rápido* por defecto al refrescar vistas.

### 2.2 Tolerancia a tags malformados y agrupación multidisco
- **Lectura resiliente:** en `crates/local/src/README.md`, cuando `lofty` rechaza un archivo entero por un frame ID3v2 corrupto, se recupera la lectura con `symphonia` (que salta frames inválidos sin abortar los demás). Además, saltar una cabecera ID3v2 corrupta al calcular la duración desde los frames MPEG evita duraciones erróneas o en cero.
- **Carpetas multidisco sin `AlbumArtist`:** si una pista carece de `AlbumArtist`, resolver discos en subcarpetas `CD1`, `CD2`, `Disc 1`, etc. al directorio padre para que no se parta un mismo álbum en entradas duplicadas, atribuyendo el álbum a los artistas compartidos o a `Various Artists`.
- **Arte local de artista:** además de `cover.*`/`folder.*`/`front.*` que ya busca `indexer.rs`, reconocer imágenes locales `artist.*` y `banner.*` dentro de la carpeta del artista para poblar la vista de Artistas sin depender de descargas externas.

### 2.3 Edición integrada de etiquetas y borrado seguro
- **Qué falta hoy:** el checklist de Ciacco v5 contempla copiar metadatos y revelar archivo en Explorer, pero no editar tags ni borrar archivos desde la propia app.
- **Mejora:** añadir edición de metadatos básicos (título, artista, artista del álbum, álbum, año, número de pista/disco, género y portada) escrita vía `lofty` dentro de `ciacco-core` (actualizando la SQLite al instante) y acción de borrado enviando a la papelera del sistema.

### 2.4 Sincronización bidireccional de playlists `.m3u` / `.m3u8`
- **Qué falta hoy:** Ciacco lee `.m3u8` sin corromper archivos del usuario, pero una edición dentro de la app no se refleja en listas respaldadas por archivo.
- **Mejora:** soportar playlists respaldadas por un `.m3u8` en disco con sincronización bidireccional y un aviso claro en la UI cuando el archivo haya sido modificado externamente antes de sobrescribirlo.

### 2.5 Conservación de historial y *stats* tras mover o renombrar archivos
- **Mejora sobre `AudioHash`:** el checklist v5 ya exige que `rating`, `love`, reproducciones y *skips* sobrevivan a reindexados. Combinar `AudioHash` con tamaño/duración al detectar altas y bajas dentro de un mismo escaneo permite reconectar automáticamente estadísticas, historial de uso, embeddings Mood v2 y letras `.lrc`/alineados guardados cuando el usuario reorganiza carpetas.

---

## 3. Smart Playlists locales potenciadas con Mood v2

Sonora implementa playlists inteligentes en servidores externos (`crates/music/src/smart.rs`) usando un árbol JSON recursivo (`all` / `any` con operadores sobre campos, orden, límite y preservación de reglas desconocidas en `Rule::Unknown` para no destruir árboles ajenos).

Ciacco puede llevar esta idea más lejos en **local**, donde Sonora no la explota igual, combinándola con **Mood v2 (CLAP ONNX)**:
- **Motor local en SQLite/Rust:** árbol de reglas (`Todas` / `Cualquiera` / negación) evaluado sobre la biblioteca indexada sin servidor externo, con importación/exportación compatible con archivos `.nsp` (Navidrome Smart Playlist) y preservación de nodos desconocidos.
- **Atributos exclusivos de Ciacco en las reglas:** además de filtros clásicos (género, año, duración, *rating*, `love`, reproducciones, *skips*, último añadido, formato lossless, *sample rate*), permitir reglas sobre **anclas CLAP y análisis DSP** (`valence`, `energía`, `instrumentalidad`, `tempo/BPM`, tonalidad y etiquetas semánticas de Mood v2). Ejemplo: *"Instrumental + alta energía + BPM > 120 + nunca saltadas"*.

---

## 4. Letras: experiencia, formatos y accesibilidad visual

*Nota: excluyendo explícitamente añadir nuevos proveedores online o más fallbacks.*

Ciacco ya dispone de `.lrc`, LRCLIB, **Lyrics Studio** y alineación palabra por palabra en local vía **ONNX (`ort`)** en desktop. Las mejoras de producto más valiosas observadas en Sonora (`crates/lyrics`) son:

### 4.1 Romanización automática bajo cada línea (con licencias permisivas)
- **Qué aporta:** cuando la pista está en japonés, chino, coreano, cirílico, griego o árabe, mostrar la lectura romanizada debajo de cada línea sin alterar la letra original, cacheando el resultado en SQLite.
- **Stack limpio compatible con MIT:** usar crates permisivas ya validadas: `pinyin` (MIT), `wana_kana` (MIT), `lindera` (MIT) y `deunicode` (BSD-3). **Prohibido** usar `kakasi` por ser GPL-3.
- **Control granular:** activar por defecto solo CJK (o por idioma en ajustes) y permitir alternar la visibilidad directamente desde la vista de Letras.

### 4.2 Soporte de TTML y voces múltiples (duetos / coros)
- **Qué aporta:** además de LRC palabra por palabra, parsear archivos `.ttml` locales respetando pistas de voz (`Lead` / `Counter` / `Backing`) para alinear duetos a izquierda/derecha o diferenciar coros en la UI de *Now Playing* y en *Lyrics Studio*.

### 4.3 Pausas instrumentales y ajuste manual de *offset*
- **Pausas instrumentales:** detectar huecos largos entre marcas de tiempo para renderizar un indicador visual animado de puente instrumental (útil especialmente en modo karaoke/fullscreen).
- **Offset manual por pista (supera a Sonora):** Sonora tiene este hueco sin resolver (issue #812). Añadir un desplazamiento rápido en milisegundos (`±50 ms` / `±100 ms`) desde la propia vista de Letras —guardado por pista en SQLite— evita tener que abrir *Lyrics Studio* completo solo para corregir un desfase constante de un `.lrc`.

---

## 5. Mejoras de ingeniería para Resonancia

Según `docs/sesiones-y-resonancia.md`, la implementación inicial de **Resonancia** en Ciacco sincroniza un solo equipo remoto por pairing LAN y corrige pista/deriva con un reconciliador cada **2,5 s** cuando el desfase supera **750 ms**. En contraste, la arquitectura de *Sonora Sessions* muestra ajustes de ingeniería directamente aplicables a `crates/ciacco-core/src/sync`:

1. **Calibración rápida de RTT y reloj monotónico:** al iniciar o unirse a una Resonancia, ejecutar una ráfaga inicial de calibración (ej. 10 pings cada 150 ms) tomando la muestra de menor RTT (y pings periódicos cada ~5 s). Calcular el desplazamiento sobre un **reloj monotónico** (`Instant`) tras leer la referencia una vez, evitando que cambios de reloj del sistema operativo o ahorro de energía rompan la sincronía.
2. **Umbrales de deriva más estrictos:** bajar el umbral de corrección desde 750 ms a **200–250 ms** (y **≤ 80 ms** tras *seek*, pausa/reanudación o cambio de pista, e incluso más fino en LAN directa para evitar efecto eco en la misma habitación).
3. **Ventana de gracia al final de pista:** si un miembro está a menos de **5 s** de terminar la canción actual, esperar a que termine de forma natural en lugar de forzar un *seek* o corte abrupto al cambiar la sesión.
4. **Números de secuencia (`seq`) monotónicos:** etiquetar cada cambio de estado de sesión con un `seq` creciente para descartar paquetes viejos o reordenados que causan saltos ("rocking") hacia posiciones anteriores.
5. **Separación de cola compartida vs cola local + cruce por metadatos:** mantener la cola de la sesión separada de la cola propia de cada dispositivo (que se restaura intacta al salir), y cuando un equipo no tenga el mismo archivo exacto en su biblioteca LAN, resolver equivalencias por **ISRC** o coincidencia normalizada de título/artista/álbum/duración (`±10 s`), evitando versiones *live*/*remix*/*instrumental* accidentales.

---

## 6. Integraciones, diagnósticos y CLI

### 6.1 Scrobbling multi-servicio en `ciacco-core`
- **Qué falta hoy:** el checklist v5 solo cubre Discord Rich Presence en desktop (`desktop-ffi`).
- **Hallazgo en Sonora (`crates/scrobble/src/lib.rs`):** abstrae bajo una interfaz común **Last.fm**, **Libre.fm**, **ListenBrainz**, **Maloja** y **teal.fm** aplicando reglas compartidas:
  - No scrobblear pistas menores de 30 s.
  - Marcar como reproducida tras superar un porcentaje configurable o los **240 s (4 minutos)** (`FULL_PLAY`).
  - Tolerancia de cierre (`END_SLACK`) de ~3 s respecto al final real de la pista.
  - Cola persistente en SQLite para reintentar scrobbles pendientes cuando el móvil/PC vuelve a tener conexión.

### 6.2 Evolución de la CLI agéntica (`cli/`)
Ciacco ya supera a Sonora en integración con agentes (API HTTP loopback, modo *one-shot* contra SQLite y servidor MCP en `cli/src/mcp.rs`). De `crates/cli/src/args.rs` conviene adoptar tres comodidades prácticas:
- **Subcomando `watch` (stream NDJSON):** emitir eventos en tiempo real (`stdout` línea a línea en JSON) de cambios de pista, estado, progreso y cola para barras de estado (Waybar, widgets, OBS, scripts).
- **Autocompletado de shells:** generar scripts de autocompletado (`PowerShell`, `Bash`, `Zsh`, `Fish`) mediante `clap_complete`.
- **Invocación directa con archivos:** permitir `ciacco <ruta_archivo>...` sin subcomando explícito para encolar o reproducir directamente desde el explorador o scripts.

### 6.3 Diagnóstico de errores legible y redacción automática de logs
- **Clasificación de fallos (`crates/music/src/trouble.rs`):** centralizar patrones de error de red, timeouts de Windows/sockets, permisos y archivos dañados para mostrar mensajes humanos claros y acciones sugeridas en UI/CLI en lugar de errores crudos.
- **Saneado automático de logs (`crates/music/src/redact.rs`):** antes de imprimir errores o exportar paquetes de soporte, pasar el texto por una función `redact()` que sustituya la ruta de usuario (`$HOME` / `C:\Users\<nombre>`) por `~`, oculte credenciales/query strings en URLs (`<redacted>`) y anonimize identificadores de usuario. Evita filtrar datos privados cuando el usuario adjunta logs en un issue.

### 6.4 Distribución en Windows
- Además del instalador planeado (Inno Setup / NSIS) y actualizador firmado con `minisign`, añadir manifiesto oficial de **WinGet** y un artefacto **portable** (`.zip` con carpeta de datos local junto al ejecutable).

---

## 7. Conectividad opcional limpia (Post-v5.0, sin DRM)

Si tras estabilizar v5.0 se decide abrir Ciacco más allá de los archivos locales y del sync LAN, Sonora demuestra dos abstracciones muy limpias que no comprometen la legalidad ni la arquitectura:

1. **Contrato `MediaSource` en `SymphoniaDecoder`:** hoy `crates/ciacco-core/src/audio/decoder.rs` abre únicamente `std::fs::File`. Abstraer la entrada sobre un stream `Read + Seek` (o lector con *HTTP Range* + caché en disco) permite que fuentes remotas entren por exactamente el mismo motor de audio: preservando **EQ de 32 bandas, multibanda, Sinestesia, gapless, crossfade y medidores**.
2. **Rasgo de proveedor compacto + capacidades declaradas:** evitar el contrato gigante de Sonora (`MusicApi` de +50 métodos) y diseñar un rasgo mínimo (~10 operaciones) acompañado de flags simples de capacidades para que Qt/QML y Jetpack Compose oculten controles que no apliquen.
3. **Primeros objetivos limpios y legales:**
   - **Servidores autoalojados:** **OpenSubsonic / Navidrome**, **Jellyfin** y **Plex** (usan protocolos documentados, soportan FLAC sin DRM y encajan con usuarios audiófilos).
   - **Radio por Internet:** streams directos MP3/AAC/OGG/HLS usando el mismo motor DSP.
   - **Streaming comercial oficial (solo si hay acceso API autorizado):** **Qobuz** o **Tidal** mediante programas de partners, evitando ingeniería inversa.

---

## 8. UX, personalización y documentación de confianza

- **Atajos totalmente reasignables (`crates/input/src/shortcuts.rs`):** almacenar un mapa `shortcut_id -> combinación` en `SettingsStore`, separando atajos por contexto (global, tabla/lista, formulario de búsqueda) para que teclas sin modificador (como `Space` o `J/K`) no bloqueen la escritura en inputs.
- **Presets de barra de reproducción:** sobre los controles configurables de v5, ofrecer 3–4 disposiciones predefinidas (*Clásico*, *Centrado*, *Compacto*, *Minimal*) seleccionables en un clic.
- **Internacionalización formal (`Fluent`):** adoptar archivos `.ftl` (Fluent) desde el arranque de Qt/QML y Android para separar textos de la lógica, manejar plurales correctamente y facilitar traducciones comunitarias.
- **Transparencia (`PRIVACY.md` y `THIRD-PARTY.md`):** publicar un documento claro de privacidad (detallando exactamente qué sale por red: LRCLIB, info de artistas, Discord, LAN) y generar automáticamente `THIRD-PARTY.md` (reforzando además el cumplimiento obligatorio de **Qt LGPLv3**).

---

## 9. Qué NO adoptar de Sonora

1. **APIs no oficiales y descifrado de streams (Spotify, Apple Music, Deezer, Tidal no oficial, YouTube InnerTube/Widevine):** alto riesgo legal (DMCA / ToS) y ruptura constante por cambios de los proveedores.
2. **Licencias virales:** cero copia de código de Sonora (GPL-3.0/AGPL-3.0) ni crates GPL como `kakasi`, `ytmusic-rs` o `rustypipe`.
3. **Dependencia de forks propios:** Sonora mantiene 6 forks (`gpui`, `symphonia`, `rodio`, `cpal`, `ytmusic-rs`, `opensubsonic-rs`), lo que dispara el coste de mantenimiento. Ciacco debe mantener sus dependencias estándar de `crates.io` y aislar parches mínimos si fueran imprescindibles.
4. **UI clonada y monolítica:** evitar copiar el esqueleto genérico de Spotify, la separación rígida en el panel derecho que impide ver Cola y Letras a la vez (hueco #1097 en Sonora) o los menús de ajustes interminables de ~18 páginas.
5. **Contrato de proveedor sobredimensionado:** evitar traits monolíticos que frenen el desarrollo y acoplen estado global.

---

## 10. Matriz de priorización sugerida para Ciacco

| Mejora | Impacto | Esfuerzo | Encaje | Capa principal |
|---|---|---|---|---|
| Indicador real de ruta HiFi (*bit-perfect* / DSP) | Alto | Bajo | v5.0 / v5.1 | `ciacco-core` + Qt/Compose |
| Recorte `elst` en MP4/AAC para gapless exacto | Alto | Bajo | v5.0 | `ciacco-core` (`audio`) |
| Offset manual rápido de letras (`±ms`) | Alto | Bajo | v5.0 | `ciacco-core` + UI Letras |
| Saneado de logs (`redact`) + errores tipados (`trouble`) | Medio | Bajo | v5.0 | `ciacco-core` + `cli` |
| Calibración RTT, `seq` y reloj monotónico en Resonancia | Alto | Medio | v5.0 / v5.1 | `ciacco-core` (`sync`) |
| Romanización CJK/no-latina (crates MIT/BSD) | Alto | Medio | v5.1 | `ciacco-core` (`integrations`) |
| Escaneo 3 niveles + detección NAS + tags vía `symphonia` | Alto | Medio | v5.0 / v5.1 | `ciacco-core` (`db`) |
| Edición de etiquetas + sync bidireccional `.m3u8` | Alto | Medio | v5.1 | `ciacco-core` + UI |
| Smart Playlists locales + reglas Mood v2 (CLAP) | Muy alto | Medio | v5.1 | `ciacco-core` + UI |
| Scrobbling multi-servicio (Last.fm, ListenBrainz, Maloja) | Alto | Medio | v5.1 | `ciacco-core` |
| Salida WASAPI exclusivo + *match track rate* | Alto (HiFi) | Medio-Alto | v5.1 | `ciacco-core` (`audio`) |
| Soporte TTML multi-voz + pausas instrumentales | Medio-Alto | Medio | v5.1 | `ciacco-core` + Lyrics Studio |
| Atajos reasignables + CLI `watch` + `clap_complete` | Medio | Bajo-Medio | v5.0 / v5.1 | `cli` + Desktop/Mobile |
| Normalización −14 LUFS + distribución WinGet/portable | Medio | Bajo-Medio | v5.1 | `ciacco-core` + Packaging |
| `MediaSource` genérico + OpenSubsonic/Jellyfin/Radio | Muy alto | Alto | Post-v5.0 | `ciacco-core` + UI |
