# Sala compartida en laboratorio

Una persona mantiene el control del reproductor; las invitadas aportan, no
heredan acceso a sus discos ni a sus cuentas. La primera pieza real es el
tablero de propuestas en memoria de `crates/ciacco-core/src/listening_room.rs`.
La distribución por defecto no activa esta sala. La fase experimental
permite probar dos clientes en el mismo equipo, **no una Jam entre dispositivos**.

## Contrato de la cola de propuestas

1. El anfitrión admite; el transporte experimental comprueba la credencial
   del invitado. Un identificador no es una credencial.
2. Solo se proponen ofertas de una selección publicada explícitamente por el
   anfitrión. La invitación no concede búsqueda por el catálogo completo,
   rutas, audio, letras, volumen, historial ni control del motor. La vista
   devuelve únicamente título, artista e identificador efímero de oferta;
   valida las etiquetas al publicarlas y no contiene el ID local.
3. Una propuesta no cambia la cola. El anfitrión aprueba/rechaza; al aprobar
   [el anfitrión de laboratorio](../../crates/ciacco-core/src/agent_api/jam.rs)
   comprueba que la pista siga en la biblioteca y la encola antes de marcar
   la propuesta como aprobada. Una segunda aprobación no vuelve a encolarla.
4. Hay límites por invitado y sala; retirar invitado u oferta limpia sus
   propuestas. Cerrar vacía todo. Un identificador de una sala anterior no
   vuelve a ser válido al abrir otra.

El módulo tiene cinco tests aislados (flujo, límites, revocación, cambio
de sala y vista acotada del invitado). No son pruebas de red entre dispositivos.

## Requisitos del transporte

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


### Verificar el panel

Desde el directorio Ninja de Debug, ejecuta la [prueba del panel](../../desktop/tests/quick/tst_jam_host_lab.qml) con el ejecutor Qt y `CIACCO_TEST_JAM_LAB=1`. Repite con `0` para comprobar que queda oculto. Verifica la aprobación única y la revocación con un perfil temporal.

## Cliente Android de laboratorio

El canje de invitación es de un solo uso. Caduca tras 120 segundos, al emitir otra invitación, al cancelarla o al cerrar la sala. El cliente recibe una credencial distinta y revocable. Mantén el transporte limitado al equipo local hasta validar emparejamiento, cifrado y permisos entre dispositivos.

- **Cliente Java.** Con `CIACCO_JAM_TLS_PYTHON` apuntando a Python con `cryptography` y `CIACCO_JAM_TLS_JAVA_HOME` a JDK 21, ejecuta `cargo test --locked -j 2 -p ciacco-core --features jam-loopback --lib jam_tls_guest_redeems_one_time_invite -- --ignored --nocapture`. Comprueba canje, rechazo de reutilización, ancla o SAN erróneos y revocación.
- **APK separado.** [El script de laboratorio](../../scripts/windows/build-jam-android-lab.ps1) genera `com.ciacco.jamlab` para API 29 o posterior. El prototipo usa HTTPS y restringe los destinos a `127.0.0.1` y `10.0.2.2`. La compilación y la prueba Java no validan un teléfono.
- **Anfitrión USB.** `python -I scripts/windows/jam_usb_host.py --self-test` es una receta histórica vinculada a un binario de pruebas local y al hash fijado en el [script](../../scripts/windows/jam_usb_host.py). No funciona en un checkout limpio ni acredita un build posterior; no sustituyas el hash para hacerla pasar. Para comprobar el código actual usa la prueba de Cargo del cliente Java. El ensayo del anfitrión usa Windows sin ADB; las credenciales y el ancla son efímeras.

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
