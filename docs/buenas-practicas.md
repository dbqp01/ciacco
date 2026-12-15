# Buenas prácticas — código, desarrollo y revisión visual

Guía operativa para humanos y agentes. Las fuentes normativas siguen siendo
`AGENTS.md`, `docs/arquitectura.md`, `docs/verificacion-v5.md`, `bench/README.md`
y `docs/estandares-skills-por-capa.md`; este documento resume el criterio diario
para no perder tiempo ni repetir errores.

## Criterio general

- **Cambio mínimo que resuelve el problema** (Ponytail): evita mezclar refactors,
  renombres o mejoras no pedidas en el mismo diff.
- **El core manda:** estado de negocio, cola, biblioteca, DSP, sesiones y
  proveedores viven en `ciacco-core`; los shells traducen comandos y dibujan
  snapshots/eventos.
- **Verifica antes de afirmar:** compilar no es probar. Una fila `[x]` del
  checklist exige evidencia ejecutada (comando, salida, entorno y límites).
- **Trabajo concurrente:** revisa `git status`, no reviertas cambios ajenos y
  acota tu propiedad por archivos/capas.
- **Sin efectos laterales no pedidos:** no hagas commits, ramas, instaladores,
  releases ni instales herramientas salvo pedido explícito.

## Código — qué no hacer

- No dupliques en QML o Compose lógica que ya existe en el core (cola, índice,
  shuffle/repeat, DSP, sesiones, indexado, proveedores).
- No accedas a SQLite ni a archivos de audio desde los shells; no acoples
  `ciacco-core` a Tauri, Qt/QML, `HWND`, JNI de Activities ni rutas fijas de
  plataforma.
- No copies la arquitectura Tauri/Svelte de 4.6.2 ni migres su SQLite,
  `localStorage` o protocolo sync. 4.6.2 es la referencia de producto y diseño;
  `src/` y `src-tauri/` solo se tocan en tareas explícitas de esa versión.
- No uses `unwrap()`/`expect()` en rutas recuperables de producción ni silencies
  errores con `catch {}` o logs vacíos. En la frontera devuelve errores tipados y
  accionables.
- No filtres secretos, tokens, cookies, rutas personales ni payloads de
  proveedores en respuestas, HTML o logs; redacta la configuración sensible.
- No añadas DRM/descifrado, scrapers, claves de proveedores ni código o binarios
  GPL al repo MIT; los conectores viven aparte (`docs/plugins.md`).
- No añadas dependencias, cambies el lockfile o el toolchain sin justificarlo y
  verificar versiones; conserva el linter/formateador existente.
- No bloquees el hilo de audio (sin allocaciones, locks, I/O ni esperas de red en
  el callback) ni el hilo GUI con I/O síncrono evitable.
- No animes propiedades de layout por frame ni dejes animaciones o relojes
  activos sin ventana visible/foco o con movimiento reducido.
- No dejes en el índice de git perfiles, DB, `agent.json`, tokens, cookies,
  capturas con biblioteca real ni artefactos de build.
- No ejecutes builds Debug y Release a la vez (comparten `target/cxxbridge`); no
  midas rendimiento en Debug.
- No marques `[x]` en `docs/checklist-producto-1.0.md` por leer código o compilar.
- No dispares un tag `v5*` mientras `desktop-release.yml` y `android-apk.yml`
  (legacy 4.6.x) sigan escuchando `v*` sin revisar.

## Código — qué sí hacer

- Entiende el flujo completo antes de tocar: UI → bridge/FFI → core →
  persistencia y vuelta. Si cambia un contrato, actualiza todas las capas y
  consumidores a la vez.
- Valida en las fronteras (entradas, configuración, rutas, tamaños, permisos) con
  tipos y unidades explícitos, defaults documentados y errores útiles.
- Reutiliza las piezas existentes: `contracts.rs`, `Player`, `SettingsStore`,
  `AppPaths`, `JobManager`, `EventSink`, `LibraryRepository`, `AudioAnalyzer`.
- Añade una prueba pequeña cuando la lógica no sea trivial; para permisos y
  contratos incluye el caso rechazado. Core/CLI se cubren en M1; UI en M2.
- Mantén `ciacco-core` puro y testeable; donde haga falta determinismo, inyecta
  reloj/aleatoriedad (como hace `Synesthesia.js`) en vez de depender del entorno.
- Cuida el rendimiento por diseño: render bajo demanda, pausa fuera de foco,
  buffers reutilizados, cero asignaciones por frame en rutas calientes y trabajo
  pesado fuera del hilo GUI.
- En QML/Compose usa tokens de `Theme.qml`/`CiaccoTokens.kt`, contraste AA, foco
  visible, nombres/roles accesibles, `transform`/`opacity`, movimiento reducido y
  objetivos táctiles `>= 48 dp`.
- Mantén el diff acotado y el estilo del código vecino. Actualiza el documento
  dueño de cada decisión (arquitectura, plugins, verificación, checklist) solo
  cuando cambie un contrato o una decisión duradera; evita duplicar reglas.

## Desarrollo — flujo recomendado

1. **Contexto:** lee `AGENTS.md` y `docs/README.md`; identifica gestor, lockfile,
   runtime, scripts de calidad y convenciones del área. Revisa `git status` y no
   toques cambios ajenos.
2. **Alcance:** reproduce o entiende el problema; decide el cambio más pequeño y
   en qué capa vive.
3. **Implementación:** haz el cambio, añade/ajusta pruebas y actualiza consumidores
   y contratos afectados.
4. **Verificación:** elige el modo mínimo en `docs/verificacion-v5.md`:
   - Docs: enlaces/rutas.
   - `ciacco-core`/CLI: **M1**.
   - `desktop/`/`desktop-ffi`: **M2**; añade **M4** si cambia una vista.
   - Android: **M7** (o evidencia del job de CI).
   - Rendimiento/efectos: **M2 Release + M9**, protocolo de `bench/README.md`.
   - Modelos: **M1 + M6**; plugins: **M1 + M8**.
5. **Evidencia:** reporta con la plantilla del runbook: fecha/rama/commit, modo,
   entorno, resultado (`PASS/FAIL/PARCIAL`), evidencia y lo no cubierto.
6. **Cierre:** deja claro qué falta o no se pudo probar. No hagas commit, push,
   release ni instalación sin pedido explícito.

### Concurrencia

- No ejecutes Debug y Release a la vez; comparten cabeceras en `target/cxxbridge`.
- No reutilices `agent.json` ni el perfil personal para pruebas automáticas; los
  daemons de test usan perfiles temporales con lock propio.
- Si otro agente edita los mismos archivos, integra su trabajo; no lo reviertas.

## Perfiles, datos y privacidad

- **Tests, CI y QA visual automatizado:** usa perfiles temporales/fixtures
  sintéticos en `%TEMP%` o una ruta ignorada. Nunca metas datos personales en
  archivos versionados ni en commits/issues.
- **Mediciones locales con biblioteca real:** copiar un perfil real a una ruta
  ignorada por git (por ejemplo `desktop/build*/...` o `%TEMP%`) es válido para
  medir rendimiento con una biblioteca de campo. Reglas:
  - copia, no muevas ni modifiques el perfil original;
  - no hagas `git add` de la copia, capturas, DB, logs ni portadas;
  - si la copia incluye `agent.json`, tokens o cookies, no los uses ni los
    publiques; para medición no hacen falta (usa `--no-agent-api`, `--no-sync`,
    `volume = 0` cuando aplique);
  - las capturas/logs con datos personales son solo para inspección local; no se
    adjuntan a commits, issues ni docs;
  - limpia la copia cuando ya no la necesites.
- **Credenciales:** `agent.json` es una credencial de sesión; no se imprime, no se
  edita a mano y no se comparte. Relee `docs/reglas-uso-agentico.md`.

## Revisión visual — buenas prácticas

### Preparación

- Usa un perfil temporal con fixture sintético; para rendimiento puedes usar una
  copia local de perfil real según la sección anterior.
- Activa `QT_ASSUME_STDERR_HAS_CONSOLE=1` para detectar warnings QML; una corrida
  con warnings de carga no cuenta como válida.
- Guarda capturas en `%TEMP%` o ruta ignorada, con nombres estables
  (`02-home.png`, `04-play.png`, `10-settings.png`, …). No uses capturas con
  datos personales como evidencia versionada.
- Si comparas con la referencia 4.6.2, recuerda que el objetivo de v5 es un
  estilo y una experiencia similares o casi idénticos, mejorados con features
  nuevas; documenta las diferencias intencionales, no copies su implementación.

### Recorrido mínimo

- **Desktop:** Inicio, Biblioteca/Canciones, Álbumes, Artistas, Géneros,
  Carpetas, Playlists, Buscar, Cola, En reproducción, Letras/Lyrics Studio,
  Ecualizador, Ajustes (biblioteca, audio, apariencia, sync, plugins) y ventana
  flotante. Añade Onboarding si tocaste el primer arranque.
- **Tamaños:** 1536×864 lógico (1920×1080 al 125 %) y ventana compacta mínima
  (960×620). Si el cambio afecta layout, revisa 100/125/150/200 % DPI.
- **Estados:** tema oscuro y claro; acento desde portada y fallback neutro;
  portada clara/oscura; reproduciendo/pausado/sin pista; carga/error/vacío;
  `lite`, `subtle`, `off` y movimiento reducido; foco de teclado, IME y
  Narrator/TalkBack en lo que aplique.

### Qué mirar

- Recortes, textos truncados, solapamientos con titlebar/barra de reproducción y
  scroll que se vea detrás de controles.
- Jerarquía, alineación, espaciado, radios, sombras/glass sin artefactos y
  consistencia entre vistas.
- Contraste AA, foco visible, orden de tabulación, `Esc` cierra solo la capa
  superior y los controles tienen nombre/rol accesibles.
- Iconos legibles, fuentes correctas (sin cuadrados), animaciones sin saltos,
  cambios de vista sin parpadeos y estados que no se contaminen entre pistas.
- Sin errores/warnings QML en stderr; si el backend es software/offscreen,
  recuerda que no demuestra GPU, audio físico ni lector de pantalla.

### Rendimiento y evidencia

- Mide en **Release**, con ventana expuesta y el mismo tema/efectos entre
  corridas comparables. Sigue `bench/README.md`: 3 corridas, mediana y rango,
  `PrivateUsage` en Windows (no `WorkingSetSize`), PMF en Android físico.
- Separa estado estable por vista de las transiciones/cargas; no compares p95 de
  un tour completo con el gate de una vista estable.
- `QSG_RENDER_TIMING` desglosa tiempos del render loop (sync, render, swap), no el
  tiempo de ejecución del kernel GPU; para GPU usa timer queries o RenderDoc/PIX.
- Cierra con: commit/rama, build, SO, CPU/GPU, resolución/DPI/Hz, escenarios,
  resultados, capturas/logs, límites y lo que no se probó.

## Revisión de código — checklist rápido

- [ ] El diff es mínimo, está en la capa correcta y no incluye cambios ajenos.
- [ ] Contratos, tipos, unidades y defaults son explícitos; valida en fronteras.
- [ ] Maneja errores sin `unwrap` injustificado ni silencios; no filtra secretos
      ni datos personales en logs/respuestas.
- [ ] Tiene prueba nueva/actualizada o justificación; cubre permisos/casos
      rechazados cuando aplica.
- [ ] Cuida el rendimiento: RT-safe, sin asignaciones por frame, pausa fuera de
      foco y sin romper `lite`/movimiento reducido.
- [ ] Actualiza documentos/checklist solo con evidencia real; `[ ]` vs `[x]` es
      correcto.
- [ ] No añade al índice perfiles, DB, capturas personales, tokens ni artefactos
      de build.
- [ ] Ejecutó el modo de verificación correcto y declaró sus límites.

## Enlaces útiles

- `AGENTS.md` — reglas y mapa del repo.
- `docs/README.md` — índice de documentación.
- `docs/arquitectura.md` — capas, módulos y flujos.
- `docs/verificacion-v5.md` — modos M1–M9 y plantilla de reporte.
- `bench/README.md` — qué bench es canónico y protocolo de medición.
- `docs/estandares-skills-por-capa.md` — UI, color, toolchains y presupuestos.
- `docs/plugins.md` — plugins, sidecars y licencias.
- `docs/checklist-producto-1.0.md` — estado verificado de producto.
