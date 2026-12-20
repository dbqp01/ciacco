# Guía rápida: proveedor instalable en Ciacco v5

[Contrato completo de plugins](plugins.md) · [Ejemplo JS: Internet Radio](../../plugins/internet-radio)

## Elegir el tipo de proveedor

| Tipo | Qué contiene el ZIP | Qué hace Ciacco |
| --- | --- | --- |
| JS | `manifest.json` e `index.js` en la raíz | Ejecuta las operaciones declaradas en su entorno JS, sin un ejecutable aparte. |
| HTTP externo | `manifest.json` con `endpoint` de una API existente | Llama al servicio que ya está operativo. |
| HTTP gestionado | Descriptor HTTP con `service` y artefactos externos verificables | Tras la aceptación, el host puede preparar y arrancar el servicio por separado. |

Para que la instalación no exija levantar nada, usa el entorno JS de Ciacco o
un endpoint HTTPS ya operativo y autorizado. Un descriptor de loopback no es
por sí solo un paquete plug and play. No apuntes a un servicio de la máquina
del desarrollador como si estuviera disponible para todos.

## Del catálogo al motor de audio

1. Empaqueta el proveedor con un identificador estable, versión, `apiVersion: 1`
   y sólo las capacidades que implementa. Publica el ZIP versionado con su
   SHA-256. En `registry.json` alinea identificador, versión, runtime, capacidades
   y permisos de red con el manifiesto. No incluyas credenciales.
2. Para entrar en **Inicio** y **Buscar**, implementa `getHome` y `search` según
   corresponda. Mantén el mismo `remoteId` para una misma pista en todo el
   proveedor. Anuncia `health` sólo si implementas la operación; indica si el
   servicio responde, no si una pista concreta es reproducible.
3. Para **reproducción nativa**, declara `stream` e implementa
   `resolveStream(remoteId, quality)`. Devuelve una URL directa de audio que
   tengas permiso de reproducir, con MIME y caducidad cuando apliquen. No
   devuelvas un enlace a una página o reproductor. Para hacer seek, el origen
   debe soportar solicitudes de rango. La decodificación, cola y DSP corren
   en Ciacco: no hace falta otro reproductor.
4. Si ofreces una cuenta, déjala como función adicional. No pidas iniciar
   sesión para probar un catálogo público que no la necesita. No anuncies
   descargas, letras o importación hasta implementar y verificar cada capacidad.

## Prueba de aceptación en Windows

- En un perfil nuevo, abre **Plugins → Servicios** y usa **Ver más plugins**
  para consultar el catálogo. La entrada aparece en **Disponibles** sin copiar
  URLs; consultar no instala ni activa.
- Abre su ficha, revisa permisos y acepta cuando se solicite; instala y activa
  el proveedor. No debes
  abrir una terminal ni configurar un endpoint si el proveedor es autosuficiente.
- Busca y reproduce una pista de prueba autorizada. Confirma que avanza el
  reloj en Ciacco y aparece en su cola. Prueba Inicio si declaras `home`.
- Fuerza una caída controlada del proveedor. La biblioteca local y los demás
  plugins deben seguir disponibles. Desactiva o desinstala y comprueba que ya
  no se consulta. Un ZIP incorrecto no debe quedar instalado parcialmente.

Si declaras una biblioteca personal, prueba [la lectura de cuenta](plugins.md#lectura-de-la-biblioteca-de-una-cuenta)
con y sin autorización y comprueba el reintento de la segunda página. La
presencia de un descriptor HTTP por sí sola no prueba que exista un servicio
en ejecución ni que haya acceso a una cuenta.

## Ejemplo mínimo de catálogo y proveedor

El archivo `registry.json` usa el formato `{"plugins":[...]}`. Un repositorio
sin proveedores responde con `{"plugins":[]}`. Ejemplo de una entrada;
cambia el dominio de ejemplo y sustituye el SHA de marcador por el SHA-256
real del ZIP, en hexadecimal:

```json
{
  "plugins": [
    {
      "id": "sesiones-demo",
      "name": "Sesiones Demo",
      "version": "0.1.0",
      "runtime": "js",
      "description": "Música publicada por el propio proveedor.",
      "capabilities": ["search", "stream"],
      "allowedDomains": ["audio.example.org"],
      "allowLocalhost": false,
      "sessionOnly": false,
      "downloadUrl": "https://example.org/releases/sesiones-demo-0.1.0.zip",
      "sha256": "0000000000000000000000000000000000000000000000000000000000000000"
    }
  ]
}
```

En la raíz del ZIP, `manifest.json`:

```json
{
  "id": "sesiones-demo",
  "name": "Sesiones Demo",
  "version": "0.1.0",
  "apiVersion": 1,
  "runtime": "js",
  "entry": "index.js",
  "capabilities": ["search", "stream"],
  "allowedDomains": ["audio.example.org"],
  "allowLocalhost": false,
  "sessionOnly": false,
  "defaultEnabled": false
}
```

En la misma raíz, `index.js` define las funciones declaradas. Este ejemplo
muestra la forma de los datos: sólo es reproducible tras sustituir el host por
un origen propio que publique ese WAV.

```js
const pista = {
  kind: "track",
  remoteId: "toma-1",
  title: "Toma 1",
  artists: ["Sesiones Demo"],
  durationMs: 10000
};

globalThis.plugin = {
  search(query, kind, page) {
    const coincide = pista.title.toLowerCase().includes(String(query).toLowerCase());
    return {
      items: kind === "track" && page === 0 && coincide ? [pista] : [],
      nextPage: null
    };
  },
  resolveStream(remoteId, _quality) {
    if (remoteId !== pista.remoteId) throw new Error("not_available");
    return { url: "https://audio.example.org/toma-1.wav", mime: "audio/wav" };
  }
};
```

Para HTTP, usa los mismos resultados JSON: la búsqueda por pista llega como
`GET /v1/search?q=toma&kind=track&page=0`; la resolución como
`POST /v1/streams/resolve` con `{"remoteId":"toma-1","quality":null}`. Lee la
[tabla de llamadas](plugins.md#contrato-común) para Inicio, colecciones, letras,
importación y estado. Devuelve `nextPage` sólo si hay otra página. No uses el
enlace de descarga del ZIP como URL de audio.

## Comprobar el ejemplo sin reproducir audio

Guarda los dos archivos del proveedor en una carpeta `sesiones-demo` dentro
de la carpeta temporal de Windows. Parte de la [CLI compilada desde la rama](../../cli/README.md#compilar-desarrollo).
Ejecuta desde la raíz del repositorio en una consola sin `CIACCO_AGENT_JSON`.

```powershell
$cli = '.\target\release\ciacco.exe'
$origen = Join-Path $env:TEMP 'sesiones-demo'
$perfil = Join-Path $env:TEMP ("ciacco-proveedor-" + [guid]::NewGuid().ToString('N'))
$opciones = @('--no-launch','--app-data',$perfil)
& $cli @opciones plugin install $origen
if ($LASTEXITCODE) { throw 'Revisa el manifiesto y el archivo index.js' }
& $cli @opciones plugin list
& $cli @opciones plugin search sesiones-demo toma --page 0
```

La última orden debe rechazar la búsqueda porque `defaultEnabled` es `false`.
Para probar el caso autorizado, activa **Sesiones Demo** en el escritorio con
ese mismo perfil. Otra opción para ensayar solo este ejemplo local consiste en
cambiar `defaultEnabled` a `true` en una copia de la carpeta y repetir la
instalación en un **perfil temporal nuevo**.

Con la fuente habilitada, la página 0 debe devolver `toma-1` y la 1 debe estar
vacía. `plugin resolve sesiones-demo toma-1` devuelve la dirección de ejemplo y
`audio/wav`. Con el identificador `falta` debe fallar. Ninguna de estas
comprobaciones necesita descargar el WAV. El dominio de ejemplo no acredita
que se pueda reproducir audio.

## Mantenimiento

Para distribuir versiones nuevas sin romper clientes anteriores, conserva la
entrada heredada en `plugins` y consulta las [reglas de selección y consentimiento](plugins.md#catálogo-de-repositorios)
para `pluginsV2`. Si declaras `artist_tracks`, prueba página inicial, continuación,
cobertura `published` o `popular` y rechazo sin permiso según el [contrato](plugins.md#contrato-común).

Publica cada revisión con un ZIP versionado y un SHA nuevo; no reemplaces
silenciosamente el contenido de un ZIP publicado. Revisar una actualización del
catálogo no equivale a instalarla. Redacta los secretos y no guardes URLs
privadas en el índice; el SHA verifica los bytes, no la identidad del autor.
