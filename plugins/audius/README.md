# Audius para Ciacco · piloto voluntario de Windows Desktop

La compilación de desarrollo de **Ciacco v5 para Windows** incluye la fuente como opción. No se activa por defecto, no se publica en el Marketplace y no está habilitado para Android en este piloto.

Consulta el catálogo público de Audius desde **Buscar** y reproduce en línea los temas que Audius autoriza para acceso anónimo. No importa canciones, no descarga archivos y no inicia sesión. No es una integración de YouTube Music ni un reproductor oficial de Audius.

## Antes de usarlo

- Usa una compilación de Ciacco que aplique `sessionOnly` y exponga `ciacco.sessionOnly === true` en el entorno JS. Una instalación en un host antiguo no basta: el adaptador rechaza el acceso antes de la primera consulta. No omitas esta comprobación.
- La búsqueda envía el texto que confirmas a Audius. Al reproducir se consulta de nuevo la disponibilidad del tema y se solicita el audio a Audius o a sus nodos. Se aplican los [términos de la API](https://audius.co/documents/ApiTerms.pdf), la [política de privacidad](https://audius.co/documents/PrivacyPolicy.pdf) y las condiciones de la música, incluida la [Open Music License](https://openaudiofoundation.org/open-music-license.pdf) donde corresponda.
- Los controles multimedia de Windows pueden mostrar título, artista y álbum durante la sesión. No se ha verificado qué conserva Windows por su cuenta tras cerrarla. El ensayo de desarrollo no consulta el historial de reproducción del dispositivo.
- En las pruebas de los endpoints públicos no fue necesario autenticarse. El código no incluye ni solicita una clave, cuenta, cookies o credenciales. Si el servicio requiere autorización, se detiene; si limita las peticiones (429), espera y vuelve a intentarlo más tarde. No se habilitan pistas privadas, restringidas a aplicaciones o de pago.

## Desde Ciacco

Abre **Fuentes → Incluidas en Ciacco → Audius**. Revisa los permisos y los enlaces de términos, privacidad y licencia. Si estás de acuerdo, marca **Acepto usar Audius** y pulsa **Instalar y activar**. También puedes revisar las condiciones durante el recorrido inicial. Estos pasos no realizan búsquedas ni inician la reproducción.

Un paquete instalado por ZIP, URL o catálogo no se activa por ser de Audius. Si reemplaza el contenido incluido, búscalo en **Otras fuentes instaladas** y revisa el manifiesto real antes de aceptar. La preferencia de activación se conserva; las pistas de la sesión, no.

## Instalación manual en desarrollo

Usa un perfil de pruebas. Verifica primero la compilación compatible, la procedencia del ZIP y su SHA-256 por un canal independiente. Cierra la instancia que esté usando ese perfil.

Si tienes el código fuente, ejecuta estos comandos desde la raíz del repositorio con la CLI y el escritorio de esa misma compilación en el PATH de PowerShell. Si recibiste un ZIP de pruebas, extráelo en una carpeta nueva y sustituye `.\plugins\audius` por la ruta de la carpeta que contiene `manifest.json`:

```powershell
$perfil = Join-Path $env:TEMP ("ciacco-piloto-" + [guid]::NewGuid())
$null = New-Item -ItemType Directory -Path $perfil
$opciones = @('--app-data', $perfil, '--agent', (Join-Path $perfil 'qa-agent.json'), '--no-launch')
ciacco @opciones plugin install .\plugins\audius
if ($LASTEXITCODE -ne 0) { throw "No se instaló el piloto" }
ciacco @opciones --json plugin list
```

Comprueba que la fuente coincide con el código esperado, declara `sessionOnly: true`, y solo permite `api.audius.co`. Si aceptas usar ese catálogo:

```powershell
ciacco @opciones plugin accept-session audius
if ($LASTEXITCODE -ne 0) { throw "No se activó el piloto" }
ciacco_desktop --app-data $perfil --no-agent-api --no-sync
```

En esa ventana de Ciacco, elige **Buscar → Explorar Audius** para las tendencias semanales. O escribe un título y pulsa **Buscar en Audius**. El botón de reproducción prepara el tema en línea; **Cancelar** interrumpe la selección pendiente si el reproductor aún no la ha aplicado. **Solo biblioteca** vuelve a los resultados locales. No hay descarga, favoritos, inicio de sesión ni importación de listas.

El piloto no tiene URL de distribución. Para quitarlo tras salir de Ciacco, en la misma sesión de PowerShell: `ciacco @opciones plugin uninstall audius`. El perfil temporal es independiente de la biblioteca habitual.

## Contrato y pruebas

- API JS v1: `search` y `stream`; únicamente HTTPS a `api.audius.co`, sin servidor local ni almacenamiento del adaptador. [Referencia de Audius](https://docs.audius.co/api/) y [esquema oficial](https://github.com/AudiusProject/apps/blob/main/packages/docs/docs/public/openapi.yaml).
- `search`: temas públicos, páginas desde cero (20 filas de origen); se descartan duplicados por ID exacto dentro de la página y filas sin metadatos de acceso suficientes. Algunas páginas pueden devolver menos filas o quedar vacías tras el filtrado. `nextPage` está disponible para clientes que lo consuman. En la CLI especifica `--page 0` para la primera página. No se autodescargan imágenes desde nodos externos.
- `resolveStream`: vuelve a consultar el ID exacto, valida acceso y usa la ruta oficial de streaming MP3. No devuelve enlaces de preescucha, descarga ni URLs firmadas incluidas en la respuesta. No se garantiza búsqueda temporal para todos los nodos de audio.
- `python scripts/test-audius.py -v` usa la CLI de depuración del repositorio o `CIACCO_CLI`. Ejecuta Boa en perfiles temporales, con datos sintéticos y sin dominios autorizados. Solo se simula la respuesta HTTP. La CLI debe aplicar la política de sesión real y el contrato de errores cerrados. Se comprueba también que el adaptador rechace un host sin esa política y que no se filtren excepciones arbitrarias. Esto no sustituye la prueba integrada del reproductor ni una comprobación con el proveedor.
- Errores de sesión: el host traduce los mensajes exactos `rate_limited`, `restricted`, `not_available` y `temporarily_unavailable` de un `Error` nativo a textos fijos. Una entrada no válida (por ejemplo, más de 256 caracteres o una página superior a 10 000), una respuesta malformada u otra excepción muestran el mensaje genérico sin datos del proveedor.
- Para una comprobación en línea deliberada, utiliza un perfil temporal en un host compatible, busca una obra permitida para el uso previsto y comprueba que el autor, título y permisos siguen vigentes al pulsar reproducir. No guardes la respuesta ni el audio en el repositorio.

## Condiciones de publicación

No distribuir hasta confirmar en cada cliente que la sesión no deja pistas, identificadores, metadatos, consultas, caché de audio, URLs de nodos ni otros datos de Audius disponibles al cerrarse. Probar también exportación de listas, colas mixtas, desinstalación, reinicio y fallos. Deben mantenerse los archivos y filas locales. La marca del manifiesto no sustituye a la implementación del host.

La ficha de escritorio facilita los enlaces a términos, privacidad y licencia y presenta el título y el nombre del artista cuando se conocen. Esto **no acredita por sí solo los derechos de cada obra**. Antes de distribuir o monetizar, revisar licencias alternativas, derechos, políticas de la API, límites y requisitos de identificación de la aplicación. Para uso comercial, completar la atribución por grabación donde se escucha: licenciante, titular de los derechos y aviso de copyright correcto, referencia a la OML y enlace a la obra cuando sea razonablemente posible, además del procedimiento de retirada aplicable. No deducir el titular a partir del nombre del usuario. Validar estos puntos también en Android antes de habilitarlo allí.

El código del adaptador tiene la licencia MIT del repositorio. Esa licencia no se extiende a las grabaciones ni a sus metadatos.
