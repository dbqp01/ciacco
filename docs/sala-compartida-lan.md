# Sala compartida: primera pieza para Windows

Una persona mantiene el control del reproductor; las invitadas aportan, no
heredan acceso a sus discos ni a sus cuentas. La primera pieza real es el
tablero de propuestas en memoria de `crates/ciacco-core/src/listening_room.rs`.
La distribución por defecto no activa esta sala. La fase experimental
permite probar dos clientes en el mismo equipo, **no una Jam entre dispositivos**.

## Contrato de la cola de propuestas

1. El anfitrión admite; el eventual transporte debe autenticar antes de
   obtener un identificador de invitado. Un identificador no es un secreto.
2. Solo se proponen ofertas de una selección publicada explícitamente por el
   anfitrión. La invitación no concede búsqueda por el catálogo completo,
   rutas, audio, letras, volumen, historial ni control del motor. La vista
   devuelve únicamente título, artista e identificador efímero de oferta;
   valida las etiquetas al publicarlas y no contiene el ID local.
3. Una propuesta no cambia la cola. El anfitrión aprueba/rechaza; al aprobar
   se recibe el identificador local para encolar, una sola vez. La futura
   integración valida que la pista siga en la biblioteca local.
4. Hay límites por invitado y sala; retirar invitado u oferta limpia sus
   propuestas. Cerrar vacía todo. Un identificador de una sala anterior no
   vuelve a ser válido al abrir otra.

El módulo pasó cinco tests de Rust aislados (flujo, límites, revocación, cambio
de sala y la vista acotada del invitado). No se incrusta un servidor nuevo ni se altera el emparejamiento existente.

## Gate del transporte antes de usarlo

- Inicio/desactivación explícitos, alcance exclusivo de red local. No
  reutilizar el token de sincronización ni abrir puertos WAN.
- Confirmar al invitado en la ventana del anfitrión y usar credenciales
  temporales vinculadas a esa sala; revocar al expulsar o cerrar.
- Diseño privado por defecto: sin enviar contenido ni almacenar invitados.
  La pantalla muestra participantes, permisos y propuestas antes de aprobar.
- Fijar protocolo antes de implementar: autenticidad y protección de
  invitación, límite de conexiones/mensajes, ritmo de rastreo de estado,
  reintentos idempotentes y separación entre autenticar y moderar.
- Validar anfitrión e invitado en equipos separados antes de anunciarlo.
  En Windows local, solo el anfitrión controla la salida y la reproducción.


## Laboratorio de extremo a extremo, solo este equipo

La opción Cargo `jam-loopback` no entra en los paquetes normales. Reutiliza
el transporte HTTP de loopback ya existente,
limitado a 127.0.0.1, y no inicia escucha propia, descubrimiento ni WAN. Con
la opción compilada, el anfitrión todavía tiene que abrir la sala y admitir
invitados explícitamente. Las credenciales del invitado se generan con
aleatoriedad del sistema, no se escriben en disco ni sirven en el agente
general. Desde la sala solo se ve la lista publicada. El anfitrión puede
retirar ofertas, revocar invitados y cerrar la sala; vence tras una hora.

```powershell
cargo test --locked -j 2 -p ciacco-core --features jam-loopback --lib jam_loopback_host
cargo build --locked -j 2 -p desktop-ffi --features jam-loopback
```

La segunda orden es una compilación **Debug**, úsala con un shell Qt Debug
y un perfil de QA. Para la consola del anfitrión, ejecuta en este equipo
`python -I scripts/windows/jam_loopback.py host <perfil-QA>`; para la del
invitado, `python -I scripts/windows/jam_loopback.py guest <puerto>`. La
consola solicita la credencial sin eco. No reutilices la credencial del
agente ni publiques o pegues un código de laboratorio en otro equipo.
El anfitrión tiene que tener una cola ya iniciada para aprobar una canción;
la aprobación no puede iniciar el audio por sí sola.

La prueba HTTP usa audio sintético en un perfil temporal: abre la sala,
admite un cliente, publica una pista, recibe la propuesta, verifica que
no cambia la cola hasta la aprobación manual, rechaza aprobar con una
cola vacía y revoca el invitado. Pasó en Windows. La consola es un cliente
de laboratorio y no se distribuye una sala de red en Ciacco. Los
escenarios entre dispositivos siguen bloqueados hasta diseñar y verificar
una pareja autenticada, con transporte cifrado y autorización explícita.


## Moderación nativa en el laboratorio

En la compilación Debug con la opción anterior, ejecuta el shell con
`--jam-lab --no-sync --app-data <perfil-QA>` y deja activo el agente local.
Solo en esta combinación aparece la tarjeta **Sala compartida · laboratorio**
en Ajustes → Conexiones y Sistema. Abrir Ajustes no abre una sala. Usa
«Abrir sala local» para iniciarla, «Ofrecer pista actual» para publicar una
pista local, «Admitir invitado» para emitir su credencial y «Actualizar sala»
para consultar propuestas sin un sondeo constante. El anfitrión conserva
la decisión de aprobar, rechazar, retirar, revocar o cerrar. La consola
de invitados usa el puerto de loopback que muestra la tarjeta. Copiar la
invitación es una acción explícita; no hay QR, descubrimiento ni red.

El puente Qt llama al moderador Rust de la misma instancia. No lee ni
entrega la credencial del agente, ni agrega un listener. El código de
invitado está oculto, se borra de la tarjeta al salir y no se guarda como
ajuste. Solo el laboratorio, no el paquete normal, expone los controles.


### Verificación Windows del panel

Se reutilizó `target/qt-dev` con QML Debug y dos trabajos como máximo; no se
creó otro instalador ni portable. La prueba `tst_jam_host_lab.qml` usa el
panel dentro de Ajustes con el CoreBridge real y un perfil de prueba. Aprueba
un recorrido con teclado y ratón, un cliente HTTP de invitado separado en
127.0.0.1, una sola adición a la cola y revocación. Otra ejecución arranca
el fixture sin la opción de laboratorio y comprueba que el panel no existe.
Para correrla: en el directorio Ninja de Debug usa el runner Qt habitual
con `-input ../../desktop/tests/quick/tst_jam_host_lab.qml` y
`CIACCO_TEST_JAM_LAB=1`; repite con 0 para verificar que queda oculto.

Pasos pendientes para dos equipos: seleccionar un equipo anfitrión y un
segundo equipo de prueba de confianza, definir emparejamiento cifrado y los
permisos que se concederían, y verificar el flujo con consentimiento explícito
antes de abrir un puerto de red. Que la prueba local funcione no autoriza eso.

El EXE Debug también completó arranque/smoke con perfil temporal y devolvió
la sala cerrada, de alcance loopback, antes de cualquier acción manual.
Ejecutable local: `target/qt-dev/ciacco_desktop.exe`; SHA-256
`7e28db256e2734e37f05f9618e1a39ed9758d34ed5d7b506d8604aff3b49eaca`.

## Android como invitado: límite y siguiente experimento

Se eligió Windows como anfitrión y Android como invitado. La selección no
abre la Wi‑Fi ni el firewall. Un enlace HTTPS normal en el navegador de
Android no tiene cómo obtener confianza en un certificado de una IP privada
del equipo sin una CA de confianza preinstalada, un servicio o una operación
de confianza adicional. No se instruye saltar las advertencias, desactivar
validación, instalar una CA del sistema o exponer los datos a un tercero.
El candidato sin esos requisitos es un invitado de laboratorio pequeño,
no el lanzamiento ni la migración de Ciacco para Android.

Diseño para revisar: un QR en la pantalla del anfitrión transmite dirección,
puerto, ancla DER pública de vida corta y un código de invitación de un solo
uso. El ayudante configura un contexto TLS privado, no el sistema, que solo
confía en esa ancla y mantiene la verificación normal de nombre/IP del
servidor (SAN exacto). La clave privada solo existe en el anfitrión. No se
sigue una redirección fuera del origen. El código nunca va en una URL ni
en un registro, se consume una vez y no habilita invitados o permisos sin
la voluntad del anfitrión. Los invitados autenticados solo ven su lista
explícita, expiran con la sala y pueden ser revocados.

La primera compuerta es verificar TLS real solo en loopback: ancla correcta
y nombre correcto, discrepancia de ancla rechazada, identidad equivocada
rechazada, y alta/consulta/propuesta/revocación. Solo después tendría
sentido aprobar un alcance Wi‑Fi temporal, sin WAN ni reenvíos; antes
habría que acordar cómo instalar/ejecutar el cliente de laboratorio en
el Android concreto. No se ha instalado ni ejecutado nada en el teléfono.

Referencia primaria: [configuración de seguridad de red de Android](
https://developer.android.com/privacy-and-security/security-config).

Compuerta parcial ejecutada en Windows: `scripts/windows/jam_tls_loopback.py`
usa un proxy de QA restringido a dos rutas y 127.0.0.1, con certificados
temporales generados por `cryptography`, validación de identidad de Python
`ssl` y el agente Jam Debug real con un perfil descartable. Negoció
TLS 1.3, rechazó ancla diferente e identidad distinta, consultó una oferta,
envió una propuesta y confirmó la revocación. No agrega dependencias a la
app. Los PEM del experimento solo viven en un directorio temporal eliminado
por la prueba; el servicio de la prueba se detuvo. Aún no es emparejamiento
autenticado de Android: faltan la emisión y canje del QR, sus permisos y
el cliente, antes de pedir permiso para probar por Wi‑Fi.

### Canje único y cliente Java del laboratorio

Con la feature experimental, el anfitrión puede emitir una invitación
pendiente. Dura hasta 120 s o hasta que cierra la sala; emitir otra o
cancelarla invalida la anterior. Solo se retiene el hash en la sesión.
El código no permite ver ninguna pista; al canjearlo se consume y se
emite una credencial de invitado distinta. Siguen vigentes complejidad,
límite de invitados, caducidad y revocación. Las rutas permanecen en
el agente HTTP local de laboratorio, no son un transporte Wi‑Fi.

Se agregó un cliente Java aislado (`devices/tools/jam-lab/JamPinnedGuest.java`)
y un test explícito: `cargo test --locked -j 2 -p ciacco-core
--features jam-loopback --lib jam_tls_guest_redeems_one_time_invite --
--ignored --nocapture`, con `CIACCO_JAM_TLS_PYTHON` apuntando a un
Python que ya tenga cryptography y `CIACCO_JAM_TLS_JAVA_HOME` al JDK 21.
Pasó negociación TLS 1.3, canje Java, rechazo de reutilización, ancla distinta,
SAN distinto, consulta, propuesta y revocación. También pasaron 10 tests
ordinarios del API incluidas expiración y cancelación. El puente es de QA
y se detuvo; no valida un APK, QR físico ni Android por Wi‑Fi.

El paso siguiente requiere implementar/revisar el transporte del anfitrión
fuera del proxy de prueba y generar una app de laboratorio que consuma un QR
de origen verificado, sin CA de sistema. Para una prueba real hay que conocer
la versión/compatibilidad TLS del Android y acordar la instalación temporal,
IP privada, alcance y cierre de la escucha. El lote se paró sin reconstruir
Qt o Android: solo quedaban 4.496.523.264 bytes libres y se conserva un piso
de 3,5 GiB. No se despejó espacio borrando artefactos o cachés del usuario.

### APK Android de laboratorio compilado, no instalado

Se reutilizaron el SDK 35, Build Tools 36 y JDK 21 ya presentes:
`powershell -File scripts/windows/build-jam-android-lab.ps1`.
No usa Gradle, NDK, nuevas dependencias ni permisos especiales aparte de
Internet. Es un paquete separado (`com.ciacco.jamlab`, API 29+):
solo permite 127.0.0.1 o 10.0.2.2, exige HTTPS, instala el ancla pública
exclusivamente dentro de su contexto TLS y conserva la validación de IP.
La entrada de ancla/código es manual en este prototipo, no QR.
El APK de 16.790 bytes pasó firma APK v3, alineación y lectura de manifiesto.
Firma efímera de laboratorio, no clave de publicación. No se instaló ni
actualizó nada en un dispositivo.

Artefacto local: `target/jam-android-qa-9bfbbddf/Ciacco-Jam-local-lab.apk`.
SHA-256 `d982af436ed01a9e8e302f676e17f7739f64523b4859548532aa3934739bc214`.
Se reejecutó el canje en JDK del mismo cliente de transporte, con rechazo
de ancla incorrecta, sesión no reutilizable y revocación; eso no sustituye
arrancar el APK. El AVD ciacco (API 35) aparece configurado pero apagado;
su imagen de usuario existente mide ~723 MB y solo hay ~745 MB de margen
sobre el piso. No se arrancó, creó, alteró ni se usó ADB para el teléfono.

El siguiente anfitrión nativo puede usar Rustls 0.23.49
(Apache-2.0 OR ISC OR MIT) y tokio-rustls 0.26.6 (MIT OR Apache-2.0),
ya fijados y presentes localmente; no necesita criptografía propia.
Queda integrarlos detrás de una opción separada: aceptar TLS en loopback,
limitar ese transporte a las tres rutas de invitado, emitir identidad
efímera con SAN exacto y ejecutar la prueba Rust→APK en un AVD aislado.
Para intentar esa recompilación/enlace pedir al menos 5 GiB libres como
margen conservador (no es una garantía), mantener el piso de 3,5 GiB y
no ejecutar simultáneamente la compilación y el AVD. El último EXE Debug
de pruebas ronda 647 MB y hubo caídas transitorias mayores al recompilar;
aquí no se intentó enlazar el nuevo anfitrión con solo ~4,20 GiB libres.

### Sesión USB mantenida (solo laboratorio, aún sin dispositivo)

`python -I scripts/windows/jam_usb_host.py --self-test` reutiliza el exacto
ejecutable de pruebas Rustls Windows `target/debug/deps/ciacco_core-e03d31eb46ec6741.exe`
(SHA-256 `0d118dcc1c4f75bfbe03384fbc8da257ca290f801eaf59e1eeb27d325fd4f47b`).
Primero verifica que el hash sea el esperado; no recompila ni usa ADB.
Un cliente Windows ordinario verificó invitación de un solo uso, lista,
propuesta, aprobación que deja dos filas en la cola sintética silenciada,
revocación y cierre de la escucha. El anfitrión proporciona el mismo TLS
nativo en 127.0.0.1, con CA efímera de laboratorio y SAN IP 127.0.0.1.

Sin `--self-test`, abre una concesión de hasta 45 segundos y anuncia el directorio
temporal. Sus únicos controles son `invite.json` (puerto, ancla DER y código
temporal; no es el token del agente), `status.json` (estado público del
laboratorio del anfitrión), `moderate.json` (buzón local con acción `approve`
o `revoke` e identificador que debe existir en esa sesión), y el marcador
`stop`. Cada acción se consume una vez. El anfitrión se cierra al parar,
vencer o descender de 3,5 GiB libres; borra la invitación y no deja
servicios abiertos. Preparar todo el dispositivo antes de iniciar la concesión.
Un nuevo arranque emite otra ancla y otro código.

USB posterior, no probado en ningún teléfono: APK de laboratorio Android 10+,
cable de datos y autorización explícita del dueño. El dueño activa depuración
temporal si decide hacerlo y confirma el equipo. Identificar únicamente su
dispositivo y pedir permiso para el APK exacto y un solo túnel de reversa
hacia el puerto local indicado, que se quita al terminar. El APK selecciona
127.0.0.1, por lo que conserva el SAN y la verificación TLS; no se abre la
Wi‑Fi ni el firewall. Eliminar también el APK de prueba si esa es la limpieza
acordada. Nada de esto se hizo al validar el anfitrión desde Windows.
