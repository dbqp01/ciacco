# Informe: Sonora 0.53

> [!NOTE]
> **Análisis externo de referencia (no normativo).** No se reutiliza código de Sonora
> (GPL/AGPL); las ideas filtradas para Ciacco están en
> `docs/mejoras-ciacco-desde-sonora.md`.

Fecha del análisis: 2026-12-13. Repositorio: <https://github.com/sonorahq/sonora> (rama `main`, versión 0.53.0, changelog del 2026-12-08).

## Ficha técnica

| Dato | Valor |
|---|---|
| Lenguaje | Rust, edition 2024, workspace de 34 crates |
| UI | GPUI (fork propio de Zed), sin webview salvo logins y PO tokens |
| Tamaño | ~292.000 líneas de Rust (incluye tests y ejemplos) |
| App | GPL-3.0-or-later |
| Servidor de sesiones | AGPL-3.0, repo aparte: <https://github.com/sonorahq/sonora-sessions> |
| Nacimiento | 2026-08-03; ~4,5 meses de vida |
| Estrellas | ~3.700 |
| Idiomas | 21 locales con Fluent; `en-US` al 100% |
| Issues abiertos | 112 en el momento del análisis |
| Distribución | Brew, AUR, Flatpak, Snap, AppImage, Nix, WinGet, instalador y portable |

**Resumen ejecutivo.** Sonora es un cliente de música nativo y muy completo, más maduro en producto que en ingeniería. Su fuerza no es el rendimiento ni una idea original de UI, sino la amplitud: diez proveedores, biblioteca local, letras con karaoke y romanización, salida de audio cuidada, descargas cifradas, CLI e integraciones. Su debilidad es la legalidad de varios proveedores (APIs no oficiales y descifrado), la fragilidad de esos mismos proveedores, el coste de mantener seis forks y una superficie de bugs alta para su edad. Como referencia de producto e ideas es excelente; como código no se puede reutilizar en Ciacco por licencia.

---

## 1. Funciones específicas

### 1.1 Proveedores y catálogo

Sonora trata todos los proveedores con el mismo contrato (`crates/music`) y un motor de reproducción común (`crates/engine`). La UI solo ve rasgos y modelos, nunca un crate de proveedor concreto.

| Proveedor | Acceso | Catálogo / biblioteca | Audio máximo | Rasgos propios |
|---|---|---|---|---|
| **Local** | carpetas del disco | escaneo, etiquetas, portadas, playlists `.m3u`, edición de tags, borrado | FLAC/ALAC/WAV/AIFF/MP3/AAC/Vorbis/Opus, hasta el archivo | letras embebidas y sidecar `.lrc`/`.ttml`, banners de artista, huella para archivos movidos |
| **Subsonic / Navidrome** | token | biblioteca del servidor, listas inteligentes, shares, radio | FLAC/ALAC/transcodificación | descargas planas, playlists inteligentes, radio |
| **Jellyfin** | contraseña o Quick Connect | biblioteca, favoritos, playlists, mixes | FLAC/ALAC/transcodificación | control remoto del servidor, letras palabra por palabra del servidor |
| **Plex** | token | biblioteca, playlists inteligentes | FLAC/ALAC/transcodificación | control de TVs, smart playlists |
| **Spotify** | OAuth + APIs internas | biblioteca completa, carpetas, pins bidireccionales, Jam | Vorbis 320; lossless solo vía Soloist (24/44,1 FLAC) | Connect, Jam, historial, letras, créditos |
| **YouTube Music** | InnerTube, invitado o cuenta | biblioteca, historial, comentarios | AAC 256 / Opus (~256) | Cast, SponsorBlock, comentarios, letras |
| **Apple Music** | cookie `media-user-token` | biblioteca, álbumes, artistas, radios, recomendaciones | **AAC 256** (no lossless) | Widevine, sin letras |
| **Tidal** | device flow de TV | catálogo y biblioteca | **FLAC 16/44,1 y 24/192 (DASH fMP4)** | letras, créditos, radios |
| **Deezer** | cookie `arl` | catálogo, biblioteca, radios | **FLAC 16/44,1 y `FLAC_24` hasta 24/192** | letras, marcas de IA, créditos |
| **SoundCloud** | OAuth | likes, playlists, artistas, comentarios | AAC 256 | waveform, comentarios, reposts, fans |

**Faltan** Qobuz (issue abierto #2036), Amazon Music, Bandcamp, DLNA/Sonos y un selector de proveedor activo en la UI principal (#1113).

Rasgos transversales del catálogo:

- Búsqueda unificada por proveedor, portadas, radios, estaciones, historial, releases y sugerencias.
- Contrato con más de 50 métodos (`MusicApi`): catálogo, colecciones, biblioteca, playlists, créditos, letras, radios, historial, descargas, etc.
- Sistema de **capacidades tipadas** (`Features`): cada proveedor declara qué sabe hacer y la UI no muestra controles que no existen.
- Varias cuentas por proveedor (varios servidores Subsonic/Jellyfin/Plex con nombre propio).
- Calidad de streaming seleccionable; transcodificación en servidores propios; descargas y modo offline.
- "Block AI music" para filtrar canciones marcadas como generadas por IA.
- SponsorBlock y salto de segmentos (YouTube).

### 1.2 Motor de reproducción y cadena HiFi

Un solo motor para todos los proveedores (`crates/engine`, ~2.100 líneas). Dos hilos: tokio descarga/fetch y un hilo de audio que decodifica y alimenta la salida. Ni el callback de audio ni el runtime esperan a la red.

- **Gapless** con precarga y unión entre pistas; sin crossfade (issue #660 abierto).
- Decodificación con Symphonia (fork con fixes de FLAC y 32-bit), rodio (fork), rusty_aac para AAC/HE-AAC.
- Remuestreo de calidad con `ardftsrc`, ring buffer y trozos de 4.096 frames.
- **Normalización de loudness** a −14 LUFS, ReplayGain 2.0 (−18 LUFS de referencia), tope de subida ~12 dB y control de pico.
- **Ecualizador paramétrico** con preamp, tono graves/agudos, presets, perfiles guardados como archivos y reglas por dispositivo.
- Analizador de espectro y visualizador (barras / onda) alimentados desde el hilo de audio.
- **Salida**:
  - Windows: WASAPI compartido o **exclusivo** ("Direct to hardware"), con reapertura a la tasa de cada pista.
  - macOS: CoreAudio, **hog mode**, tasa por pista.
  - Linux: PipeWire/PulseAudio o ALSA directo; puede tomar la tarjeta.
  - Ajustes de dispositivo, tasa, "match track rate" y buffer (~43 ms por defecto).
- **Vault de descargas** (`crates/music/src/vault.rs`): ChaCha20-Poly1305, clave maestra en el keychain del sistema, nombres de archivo hasheados. Conserva el cifrado nativo del proveedor (Deezer sigue en Blowfish dentro del vault; Apple sigue bajo Widevine y se licencia en cada reproducción). Para servidores propios (Subsonic/Jellyfin/Plex) guarda audio plano reproducible en cualquier player.
- Caché de lo reproducido con límite de tamaño y descargas que no cuentan contra ese límite.

**Huecos HiFi:** no hay indicador de bit-perfect / Hi-Res (#1607), ni DSD, ni Dolby Atmos (#589), ni crossfade (#660). Apple Music no es lossless en Sonora. Spotify lossless solo existe a través de Soloist, que se salta EQ, normalización y visualizador.

### 1.3 Biblioteca local

- Escaneo de carpetas con profundidad configurable, detección de cambios y tolerancia a archivos movidos (huella + fecha de modificación).
- Edición de etiquetas, borrado de archivos, portadas `cover.jpg`/`folder.jpg` (también en carpetas `CD1`, `Disc 2`), banners `banner.jpg` para artistas locales.
- Letras embebidas (ID3 SYLT) y sidecar `.lrc`/`.ttml`.
- Playlists `.m3u`: una playlist respaldada por archivo se sincroniza en ambos sentidos; cambios manuales pueden sobrescribirse en el siguiente escaneo (la UI avisa).
- Playlists inteligentes (en servidores y Plex), radios, historial, favoritos, "Liked Songs", cola persistente.
- Páginas de canción con créditos, plays, playlists, descarga, comentarios y radios.

### 1.4 Letras y karaoke

Es la parte más elaborada del producto.

- **Formatos**: LRC (línea y palabra), TTML (palabra por palabra, con voces `Lead`/`Counter` para duetos), SYLT embebido y texto plano.
- **Fuentes**: Local, Subsonic, Jellyfin, Plex, Unison, Apple Music (vía lrc.red), Spotify, YouTube Music, LRCLIB, Kugou y NetEase. Orden de prioridad configurable arrastrando.
- **Ranking** (`crates/lyrics`): sincronizada > plana; palabra por palabra > línea; penaliza drift, truncado y desajustes; deduplica; puede preferir palabra por palabra aunque venga de una fuente peor situada; atribución y créditos por fuente (lrc.red y Unison lo exigen).
- **Karaoke**: resaltado palabra a palabra, barrido/brillo, pausas instrumentales, varias voces.
- **Romanización**: japonés, chino, coreano, cirílico, griego, árabe y "other"; detecta el sistema por hoja completa, cachea lecturas y muestra la romanización bajo cada línea. Solo CJK activados por defecto.
- **Ajustes**: tamaño de letra en panel y fullscreen, blur, scroll de letras planas, prioridad de fuentes, letras para archivos locales.
- **Huecos**: sin control de offset (#812), sin traducciones (#1839 abierto), Apple Music no aporta letras.

### 1.5 Descargas y offline

- Descarga por pista, álbum, playlist o selección; cola con progreso y cancelación individual desde la barra de título.
- Modo offline (solo descargas).
- Caché automática de lo reproducido, con tamaño máximo y expulsión LRU.
- Cifrado en reposo y preservación del cifrado del proveedor; para servidores propios, archivos planos.
- Copia de seguridad imposible de reproducir fuera de Sonora sin la clave maestra; el propietario de la máquina siempre puede extraerla.

### 1.6 Integraciones y CLI

- **Discord Rich Presence**: título, artista, álbum, portada, enlace al proveedor y botón; subida de portadas privadas a `covers.sonorahq.org` (en memoria, 3 horas) o servidor propio; se puede apagar.
- **Scrobbling**: Last.fm, Libre.fm, ListenBrainz, Maloja, teal.fm y MusicBrainz; umbral de porcentaje, regla de cuatro minutos y exclusión por proveedor para no contar doble.
- **Sistema**: MPRIS, bandeja, botones de la barra de tareas, controles multimedia de Windows, arranque con el sistema, instancia única, actualizador.
- **Cast**: Google Cast para YouTube Music; control remoto de Jellyfin; Spotify Connect y Jam.
- **CLI `sonora`**: habla con la app en ejecución y admite `--json`. Comandos: play, pause, toggle, next, prev, seek, current, watch, queue, lyrics, volume, mute, shuffle, repeat, providers, session, search, playlists, etc. Es una superficie muy parecida a la CLI agéntica de Ciacco.

---

## 2. UI y UX

### 2.1 Estructura

- **Barra de título**: atrás/adelante, recarga, filtro, orden, búsqueda, ajustes, fullscreen y botones configurables.
- **Barra lateral izquierda**: Home, Search, Recents; Library (Songs, Albums, Artists, Playlists); Pinned; radio y releases. Redimensionable.
- **Contenido**: cabecera de página con portada/banner, título, metadatos y acciones (Play, Shuffle, Like, Download, más); tablas ordenables con `#`, título, álbum, plays y duración.
- **Panel derecho**: una pestaña cada vez entre **Cola**, **Letras**, **Miembros** y **Comentarios**. Redimensionable. No se pueden ver cola y letras a la vez (#1097 abierto).
- **Barra del reproductor**: cuatro layouts (Classic, Centered, Compact, Minimal), modo isla, transparencia, tiempo restante, controles auto-ocultables en fullscreen.
- **Fullscreen**: portada grande, letras a la derecha, fondo ambiental derivado de la portada, controles que se esconden; transiciones animadas de entrada/salida.
- **Customize panels**: se arrastran botones entre barra de título, lateral y barra del reproductor; se pueden quitar y reordenar.

### 2.2 Pantallas

Home con estanterías, búsqueda con sugerencias, Recents, Songs, Albums, Artists, Playlists, Pinned, Radio, Releases, History, Genre, Folder, página de canción, página de artista, detalle de álbum/playlist, perfil de usuario, login/proveedores, ecualizador, settings y customize.

### 2.3 Temas y personalización

- 15 temas incluidos: Catppuccin (4), Gruvbox (4), Rose Pine (3), Dracula, Nord, Solarized (2).
- Tema **adaptativo** que toma el color de la portada; tema oscuro/claro/sistema.
- Galería de temas de la comunidad.
- Imagen o GIF de fondo con opacidad; blur de ventana/UI; esquinas; tamaño de fila; más de 200 tipografías; packs de iconos; ancho de página; ritmo de animación.
- Fondo ambiental y visualizador (barras, onda o ambos) configurables por pantalla.

### 2.4 Accesibilidad e internacionalización

- AccessKit: roles, etiquetas, posiciones en conjuntos, estados seleccionados; la cola mantiene los nodos al mover filas para lectores de pantalla.
- Atajos reasignables y navegación por teclado; formularios "keyboard centric" todavía se piden (#826).
- 21 idiomas, incluidos árabe y persa; Fluent; formato numérico local.

### 2.5 Evaluación de la UI

**Aciertos:** sistema visual coherente, densidad buena, tablas y cabeceras muy trabajadas, color adaptativo, romanización bajo la letra, personalización real (no solo temas), transiciones cuidadas, ausencia de "pills" flotantes y controles redondeados porque sí.

**Fallas:** el esqueleto es deliberadamente calcado a Spotify/Apple Music (sidebar + contenido + panel derecho + barra inferior), no aporta identidad propia; la barra superior depende de iconos sin etiqueta; el panel derecho obliga a elegir entre cola y letras; las settings ocupan una docena y media de páginas y cuestan de descubrir; no hay mini-player (#1065), ni soporte táctil (#1138), ni móvil; la columna de settings se limita a 640 px y en pantallas grandes deja mucho aire.

---

## 3. Sync: qué implementaron exactamente

### 3.1 Qué sincronizan y qué no

Hay tres cosas distintas que el usuario puede llamar "sync":

1. **Sonora Sessions**: escuchar juntos. Un anfitrión crea una sesión, comparte un código de seis cifras y todos oyen la misma canción en el mismo punto. Es el "sync" que se ve en la UI y en el CLI (`sonora session`).
2. **Spotify Connect / Jam**: entregar la reproducción a otro dispositivo de la cuenta, o compartir la cola de un Jam de Spotify. Depende de la red de dispositivos de Spotify.
3. **Playlists respaldadas por archivo**: una `.m3u` local se sincroniza con su archivo en disco. No es sync entre dispositivos.

**Lo que no hay:** sincronización de biblioteca, historial o progreso entre tus propios dispositivos. Cada instalación tiene su `state.sqlite`/`cache.sqlite` y sus descargas; no hay cuenta central de Sonora. Tampoco hay sync de la cola entre dos PCs fuera de una Session.

### 3.2 Arquitectura y protocolo

- Cliente: `crates/state/src/listening/` (~1.956 líneas en `mod.rs` + `link`, `wire`, `server`, `matches`).
- Servidor: `sonorahq/sonora-sessions`, Rust, ~1.472 líneas (`hub.rs` 812, `socket.rs` 191, `protocol.rs` 174, `proxy.rs` 111, `main.rs` 184), AGPL-3.0, Docker, detrás de un proxy TLS con Cloudflare como proxy de confianza.
- Transporte: WebSocket, un objeto JSON por frame de texto.
- Endpoint oficial: `wss://sessions.sonorahq.org/ws`; se puede apuntar a un servidor propio desde Ajustes → Reproducción → Sessions (solo se guarda si `/health` responde `ok`).
- Protocolo versión 1. Mensajes del cliente: `Create`, `Join`, `State`, `Provider`, `Leave`, `Kick`, `Ping`. Del servidor: `Joined`, `Members`, `State`, `Pong`, `Ended`, `Kicked`, `Error`.
- El servidor **sobrescribe** el campo `at` con su propio reloj y devuelve a cada cliente su `seq`, para que pueda descartar estados más viejos que el suyo.
- El servidor elimina pistas `local:` y limita `upcoming` a 100. No lee el resto del objeto de pista.
- Límites: 16 miembros por sesión, 10.000 sesiones, 3 sesiones vivas y 32 conexiones por dirección, 20 códigos erróneos cada 10 minutos, sesión vacía durante 2 minutos.
- El anfitrión que se **desconecta** pasa el rol al siguiente; el que **sale** termina la sesión.

### 3.3 Reloj y corrección de drift

Es la parte más fina del diseño.

- Ping cada 5 s, con una ráfaga inicial de 10 pings cada 150 ms para calibrar antes de que empiece la reproducción.
- Se guardan 8 muestras de ida y vuelta; se usa la de menor RTT.
- Offset = `clock_servidor + RTT/2 − clock_local`. El reloj local se lee una vez del sistema y avanza con el reloj monotónico, para que un cambio de hora no lo mueva.
- Tolerancia de drift: **250 ms**. Tras pausa/reanudación o carga de pista: **80 ms**.
- Comparación cada **2 s**; si se excede, se hace un seek al punto que dicta la sesión.
- Si la pista local está a menos de **5 s** del final, la sesión espera a que termine en vez de cortarla con una carga.
- Reconexión: 8 intentos; una búsqueda de canción que no responde se da por perdida a los 30 s.

### 3.4 Cola, anfitrión y cruce de proveedores

- Hay **una cola de sesión** (la última que alguien compartió) y **una cola propia por miembro**. La de sesión es la verdad compartida; la propia puede diferir.
- Una canción que un miembro no tiene se **queda en la cola de sesión** pero se omite en su cola local; esa persona espera o se le ofrece saltarla. El anfitrión puede mover la sesión a otra canción.
- **Cualquier miembro puede cambiar la reproducción** (play, pause, seek, canción, cola). El anfitrión solo tiene privilegios para anunciar el fin de pista, mover la sesión cuando nadie presente puede reproducir la canción, expulsar y terminar. Su propio `MODEL.md` reconoce que esto "no está resuelto".
- **Cross-provider**: cada app busca las canciones de los demás proveedores en el suyo. Primero por ISRC; si no, por nombre, artista, álbum y duración. Penaliza versiones (live, remix, acústico, instrumental, karaoke, etc.), exige que la duración no se aleje más de 10 s y avisa si solo hay copia explícita o limpia. Reintenta con backoff de 1/5/20 s y lotes de 4 canciones.
- La sesión se vuelve cross-provider en cuanto entra alguien de otro servicio; **nunca vuelve atrás** aunque esa persona se vaya.
- Los archivos locales nunca se comparten. Las portadas de Subsonic/Jellyfin/Plex tampoco, porque su enlace lleva la dirección y el token del servidor; cada miembro las carga con su cuenta.

### 3.5 Privacidad y seguridad

Se envía al servidor y a los demás miembros: nombre visible, enlace a la foto de perfil, servicios con sesión iniciada, pista actual y hasta 100 próximas (título, artistas, álbum, duración, ISRC), enlace a portada si es pública, estado de pausa y posición. No se envían archivos locales ni rutas. Está documentado en `docs/PRIVACY.md`.

**Riesgos:** no hay cifrado extremo a extremo; el operador del servidor ve todo el estado. La autenticación es solo el código de seis cifras (1 millón de combinaciones, con rate limit). Cualquier miembro puede controlar la reproducción. No hay moderación más allá de expulsar. La sesión vive en memoria y desaparece a los dos minutos sin conexiones.

### 3.6 Qué tan bien salió

- Se lanzó en **0.47.0** (2026-11-02). En **0.48.0** (2026-11-07) llegó el ajuste fino: "todos oyen el mismo momento de la canción dentro de una fracción de segundo y el final no se corta". Entre 0.48 y 0.51 se corrigieron canciones que "rockeaban" la reproducción, cambios de canción enviados a la posición anterior, colas que se vaciaban, canciones encoladas a mano que dejaban de ser del usuario, y fugas de la dirección del servidor Subsonic/Plex en las portadas.
- El changelog menciona Sessions 40 veces; hay 9 tests en el cliente de listening y 18 en el matcher de canciones.
- El servidor tiene solo **8 tests unitarios** en `hub.rs`; el resto del comportamiento se prueba a mano. Es un relay fino y razonablemente defensivo (límites, versionado, rate limit, saneado de pistas locales), pero no es un servicio endurecido para producción.
- El diseño está bien pensado: cola de sesión vs cola local, rol de anfitrión mínimo, reloj del servidor, seq para ignorar estados viejos, cruce por ISRC y fallback cuidado, privacidad de portadas. Está por encima del típico "sync" casero.
- La sensación práctica: funciona y se siente pulido para escucha remota; 250 ms de tolerancia es aceptable por headphones, pero en una misma habitación se puede notar como eco. Es un producto joven y con deuda de diseño documentada, no una pieza terminada.

**Veredicto del sync:** concepto 8/10, implementación 7/10, preparación para producción 6/10. Para Ciacco es una fuente de ideas excelente (reloj, drift, cola compartida, cruce por ISRC), pero el código es AGPL/GPL y no se puede reutilizar.

---

## 4. Aciertos

1. **Fronteras de crates estrictas.** `AGENTS.md` define un grafo de dependencias sin ciclos: `views → state → logic → lyrics → music → sound`; los proveedores dependen del contrato, nunca entre sí; `music`, `logic` y `sound` no conocen GPUI. Un cambio de proveedor recompila ese crate y el binario.
2. **Un motor, muchos orígenes.** El rasgo `Fetch` permite que local, HTTP range, DASH y CENC entren por el mismo motor y reciban EQ, normalización, gapless y salida exclusiva. Es la abstracción correcta.
3. **Pipeline de letras.** Fuentes múltiples + ranking + TTML palabra por palabra + romanización + créditos. Es lo mejor del producto y lo más difícil de igualar.
4. **Cadena HiFi real.** WASAPI exclusivo, hog mode, tasa por pista, buffer configurable, EQ paramétrico y LUFS. No es marketing.
5. **Vault de descargas.** Cifrado en reposo sin romper el cifrado del proveedor, clave en el keychain, descargas planas solo para servidores propios. Diseño honesto y bien documentado.
6. **Capacidades tipadas.** La UI no ofrece lo que el proveedor no puede hacer; evita errores en runtime y permite que un proveedor nuevo herede lo común.
7. **Documentación de producto.** `AGENTS.md`, `MODEL.md`, `PRIVACY.md`, `THIRD-PARTY.md`, `APIS.md`, changelog de 3.335 líneas. Muy por encima de la media.
8. **Amplitud y acabado.** Diez proveedores, 21 idiomas, empaquetado en siete formatos, CLI con JSON, servidor self-hostable. Es un producto, no un prototipo.
9. **CLI scriptable.** `sonora --json` con play/pause/queue/lyrics/session/providers valida la dirección de la CLI agéntica de Ciacco.

---

## 5. Fallas y riesgos

### 5.1 Licencias y legalidad

- App **GPL-3.0-or-later**; servidor **AGPL-3.0**. No se puede copiar código a Ciacco (MIT) sin relicenciar todo.
- Proveedores sobre APIs **no oficiales**: Deezer (cookie `arl` + gateway web), Tidal (device flow de TV), Apple Music (web player + Widevine), Spotify (protocolo interno + CDN), YouTube (InnerTube), SoundCloud.
- **Descifrado de contenido**: Deezer usa `BF_CBC_STRIPE` (bloques de 2.048 bytes, uno de cada tres cifrado) con una clave derivada de un secreto extraído en runtime del bundle del web player y un secreto de respaldo hardcodeado. Spotify descifra AES-CTR del CDN. Apple Music descarga el módulo Widevine de Google y descifra CENC. El README dice "no es una herramienta de piratería", pero el código hace exactamente lo que la DMCA llama eludir una medida tecnológica de protección. Es el mayor riesgo del proyecto.
- `ytmusic-rs` (su fork) y `rustypipe` son GPL-3; `opensubsonic` es MIT/Apache; `pinyin` MIT; `deunicode` BSD-3; `wana_kana` MIT; `lindera` MIT; `kakasi` **GPL-3** (no usar en Ciacco).

### 5.2 Rendimiento

No hay ninguna ventaja de rendimiento; de hecho, GPUI en una APU es un lastre:

- ~410 MB de RAM en reposo/escucha (200 MB en otro cliente nativo de Spotify).
- Fuga de memoria GPU con letras fullscreen: de 281 a 361 MB de GTT en cinco cambios de pista, sin liberar (#2321, abierto).
- "Next" tarda 3–4 s y a veces reinicia la pista actual (#2322, abierto).
- Búsqueda y play bloqueados ~20 s al arrancar hasta que Soloist inicia sesión (#2323, abierto).
- Ambient fullscreen dibujado a 30 fps y a un dieciseisavo de resolución para que rinda (#1285).
- Petición de tope global de FPS (#961); existe `frame_cap` desde 0.53, pero es un parche.
- Pico de 45–60% de un núcleo al resamplear 48→44,1 kHz (#1678, cerrado con trabajo específico).
- El trabajo de 0.52/0.53 reduce CPU de scroll/letras/fullscreen (#2279), pero confirma que el render era caro.

### 5.3 Fragilidad de proveedores

- Spotify: auth caducada 401 (#2248), Soloist devuelve 403 en Connect (#1956), cola que se reordena sola.
- YouTube: cookies rotadas, sesión invalidada tras reinicio (#561), PO tokens.
- Apple: sin CDM no hay reproducción; el CDM se descarga de Google y tiene términos aparte; solo AAC 256.
- Deezer: el secreto se extrae del bundle web y hay un fallback hardcodeado; un rediseño del player lo rompe.
- Tidal: endpoints de player oficial; cualquier cambio de API afecta.
- Cada proveedor son 3.000–9.000 líneas de Rust y mantenimiento continuo.

### 5.4 Huecos de producto

- Sin Qobuz (#2036), el proveedor HiFi obvio que falta.
- Sin crossfade/fade (#660), sin Dolby Atmos (#589), sin indicador Hi-Res/bit-perfect (#1607).
- Sin offset de letras (#812), sin traducciones de letras (#1839), sin cola y letras a la vez (#1097).
- Sin plugins/API externa (#403), sin proxy HTTP (#529), sin mini-player (#1065), sin táctil (#1138), sin valoraciones por estrellas (#1493), sin bloquear artista (#889), sin selector de proveedor activo en la UI principal (#1113), sin modo Vim (#263).
- Apple Music no tiene letras y no es lossless.

### 5.5 Deuda de diseño y de código

- `MusicApi` tiene más de 50 métodos y `models.rs` ronda los 60 KB; casi todos los métodos tienen implementación por defecto, pero el contrato es enorme. Un proveedor nuevo arrastra mucho peso.
- 34 crates y seis forks propios (gpui, symphonia, rodio, cpal, ytmusic-rs, opensubsonic-rs) atados a revisiones concretas. Compila lento y el mantenimiento no es solo de Sonora.
- `state` ronda 56.000 líneas y `views` 75.000; el estado global de GPUI concentra mucha orquestación asíncrona.
- 112 issues abiertos y una release cada pocos días en un producto 0.x; la superficie de regresión es alta.
- Sync: sin E2E, solo código como autenticación, cualquier miembro controla, `needs` nunca decrece, sesiones en memoria, 8 tests de servidor.

---

## 6. Deezer y el foco HiFi

### 6.1 Lossless por proveedor en Sonora

| Proveedor | Máximo real | ¿Lossless? | Comentario |
|---|---|---|---|
| Local | FLAC/ALAC/WAV del archivo | Sí | Sin riesgos; depende de tu biblioteca |
| Subsonic / Jellyfin / Plex | FLAC/ALAC original o transcodificación | Sí | La vía limpia para HiFi autoalojado |
| Tidal | FLAC 16/44,1 y 24/192 | Sí | DASH fMP4 para hi-res; API no oficial |
| Deezer | FLAC 16/44,1 y `FLAC_24` hasta 24/192 | Sí | Requiere `arl` + descifrado Blowfish; API no oficial |
| Apple Music | AAC 256 | **No** | ALAC va por FairPlay (`skd://`), que Sonora no soporta |
| Spotify | Vorbis 320 por el motor; lossless 24/44,1 solo con Soloist | Parcial | Soloist salta EQ/normalización/visualizador |
| YouTube Music | AAC 256 / Opus ~256 | No | — |
| SoundCloud | AAC 256 | No | Algunos lanzamientos de sello van cifrados con Widevine |
| Qobuz | — | — | No implementado (#2036) |

### 6.2 Cómo implementa Deezer

- Login con cookie `arl` obtenida del webview.
- Catálogo por la API REST pública; biblioteca y URLs de streaming por el gateway web que usa el reproductor oficial.
- Formatos por orden: `FLAC_24`, `FLAC`, `MP3_320`, `MP3_128`; si una pista no tiene máster hi-res, cae al siguiente.
- El stream llega cifrado con `BF_CBC_STRIPE`: bloques de 2.048 bytes, solo los índices 0, 3, 6… cifrados con Blowfish-CBC, IV fijo y clave derivada por pista de un secreto maestro extraído en runtime del bundle del web player. El código guarda un secreto de respaldo y verifica el MD5 del secreto reconstruido.
- Reproduce con el motor común, así que EQ, normalización y gapless se aplican.
- Coste: ~4.200 líneas en el crate de Deezer.

### 6.3 ¿Es viable para Ciacco?

**Técnicamente sí; legalmente es la parte delicada.** Para un uso personal y una app no publicada, el riesgo es bajo; para un producto distribuido, el descifrado de streams y las APIs no oficiales son un problema real (ToS y, en el caso de Apple, DMCA). Si el objetivo es HiFi:

1. **Lo limpio primero**: local + Subsonic/Jellyfin/Plex con FLAC. Cero riesgo y encaja con tu biblioteca.
2. **Qobuz** tiene API oficial para partners y catálogo Hi-Res; es el proveedor que más te aportaría y el que Sonora no tiene.
3. **Tidal** tiene programa de partners; su lossless es real (16/44,1 y 24/192).
4. **Deezer** se puede hacer, pero implica cookie + Blowfish y un mantenimiento frágil. Si lo haces, aísla el descifrado en un crate y no lo mezcles con el motor.
5. **Apple Music**: no lo implementaría. Su ALAC exige FairPlay y su ruta Widevine es la más expuesta legalmente; además Sonora demuestra que solo llega a AAC 256.

### 6.4 Lo que Ciacco necesitaría para HiFi

- Salida exclusiva / hog mode y tasa por pista (hoy Ciacco usa cpal compartido; revisar `crates/ciacco-core/src/audio`).
- Indicador de formato/tasa y bit-perfect en la UI.
- FLAC/ALAC ya están cubiertos por Symphonia; falta el camino remoto por HTTP range/DASH para que el mismo motor reproduzca proveedores.
- EQ y ReplayGain ya existen; faltaría normalización LUFS si se quiere paridad.
- Crossfade opcional (no lo tiene Sonora; puede ser diferenciador).

---

## 7. Qué copiar (ideas, no código) y qué no

| Idea | Valor para Ciacco | Cómo hacerlo | Licencia |
|---|---|---|---|
| Contrato de proveedor fino + capacidades declaradas | Alto | Rasgo `Provider` con ~10 métodos y flags; adaptadores por servicio | Propia |
| `MediaSource` en el decoder (archivo, HTTP range, DASH) | Alto | Refactor de `SymphoniaDecoder` sobre un `Read + Seek` genérico | Propia |
| Fuentes de letras múltiples + ranking + créditos | Alto | Añadir Unison/NetEase/Kugou/lrc.red a lo que ya hay; ranking propio | APIs públicas; revisar términos |
| Romanización CJK | Alto | `pinyin` (MIT) + `wana_kana` (MIT) + `deunicode` (BSD) + `lindera` (MIT); **no** `kakasi` (GPL-3) | Permisiva |
| TTML con voces y palabra por palabra | Alto | Parser propio; encaja con la alineación local de Ciacco | Propia |
| Reloj + drift para escucha conjunta | Medio | Ping/pong, muestra de mínimo RTT, tolerancia 200–250 ms, check cada 2 s | Propia |
| Cola de sesión vs cola local + cruce por ISRC | Medio | Reutilizar `Isrc` y el matcher; hold si falta la canción | Propia |
| Vault cifrado de descargas | Medio | ChaCha20-Poly1305 + keychain; preservar cifrado del proveedor | Propia |
| Capacidades por proveedor para ocultar controles | Medio | Estructura de flags simple; no hace falta el type-map | Propia |
| Salida exclusiva y tasa por pista | Alto (HiFi) | WASAPI exclusivo en Windows; CoreAudio hog en macOS | Propia |
| CLI `--json` con watch/queue/lyrics | Alto | Ya existe en Ciacco; tomar el formato de salida como referencia | Propia |
| GPUI / forks / descifrado DRM | Nada | No copiar | GPL / riesgo legal |

---

## 8. Plan sugerido para Ciacco

- **Wave A (bajo riesgo)**: contrato `Provider` + Subsonic/Jellyfin/Plex. Reutilizar `opensubsonic` (MIT/Apache). Añadir radio por Internet.
- **Wave B**: `MediaSource` en el decoder y reproducción remota por el mismo motor (EQ, gapless, posición). Cola unificada con IDs namespaced.
- **Wave C**: fuentes de letras (Unison, NetEase, Kugou, lrc.red) + ranking + romanización CJK con crates permisivas.
- **Wave D (HiFi)**: salida exclusiva, tasa por pista, badge de formato, Qobuz/Tidal si hay acuerdo oficial. Deezer solo si se acepta el riesgo.
- **Wave E (opcional)**: escucha conjunta con reloj/drift y cola compartida. Es un producto aparte; no lo mezclaría con la biblioteca.

---

## 9. Puntuación

| Área | Nota | Comentario |
|---|---|---|
| Producto | 8/10 | Amplitud, acabado y cantidad de funciones |
| Ingeniería | 7/10 | Buenas fronteras y motor; contratos enormes y forks |
| HiFi | 7/10 | Cadena de salida excelente; sin Qobuz, sin bit-perfect, Apple lossy |
| Letras | 9/10 | Lo mejor del producto |
| UI | 7/10 | Coherente y personalizable, pero derivativa y con huecos |
| Sync | 7/10 | Diseño fino; producción joven y sin E2E |
| Legal | 3/10 | APIs no oficiales y descifrado de streams |
| Rendimiento | 5/10 | GPUI en APU, fugas de GPU y arranques lentos |

**Conclusión:** Sonora es una referencia de producto y de documentación, no de rendimiento ni de legalidad. Lo que merece la pena llevarse son las ideas de arquitectura (contrato de proveedor, `Fetch`, capacidades, vault, reloj/drift) y el pipeline de letras, reimplementados con crates permisivas. El código, los forks y la ruta DRM se quedan fuera.

---

## Fuentes

- Repositorio: <https://github.com/sonorahq/sonora>
- Servidor de sesiones: <https://github.com/sonorahq/sonora-sessions>
- Changelog (0.47 a 0.53): `CHANGELOG.md`
- Modelo de sesiones: `sonora-sessions/MODEL.md`
- Privacidad: `docs/PRIVACY.md`
- Arquitectura interna: `AGENTS.md`
- Issues citados: #961, #1065, #1097, #1138, #1285, #1493, #1607, #1678, #1839, #1956, #2036, #2248, #2279, #2321, #2322, #2323.
