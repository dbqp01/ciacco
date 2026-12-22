# Ciacco v5

Reproductor de música con biblioteca local, letras sincronizadas y un editor de
tiempos por línea o palabra. El núcleo Rust alimenta el escritorio Qt/QML, Android
con Jetpack Compose y la CLI.

**Windows x64:** la [release v5.0.1](https://github.com/dbqp01/ciacco/releases/tag/v5.0.1) ofrece un instalador y un ZIP portable. `main` sigue en desarrollo; consulta el [estado de verificación](docs/verificacion/resultados.md) antes de atribuir un arreglo a esa descarga.

[Guía de Windows](docs/producto/windows.md) · [Compilar](desktop/README.md) · [Documentación](docs/README.md)

![Ciacco v5 en Windows, vista Inicio](docs/screenshots/v5-inicio.png)

*Captura de una revisión anterior. [Pantallas, fecha y alcance de la revisión](docs/producto/diseno.md#capturas-de-referencia).*

## Primeros pasos

1. Añade una carpeta en **Archivos locales**. Ciacco indexa la música en su ubicación original.
2. Usa **Ctrl+K** para buscar canciones, artistas y listas. Revisa en **Cola** qué sonará después.
3. Abre **Letra** para seguir la canción. En **Studio** puedes ajustar los tiempos y exportar una copia LRC.

El acceso a Internet está activado inicialmente. Puedes desactivarlo en **Ajustes → Conexiones y Sistema → Integraciones**. La red local tiene controles propios.
Los [plugins](docs/producto/windows.md#fuentes-y-cuentas) pueden requerir cuenta,
permisos o un servicio adicional. La disponibilidad de búsqueda, reproducción
y descarga depende de cada proveedor.

## Desarrollo

| Para trabajar en… | Empieza aquí |
|---|---|
| Escritorio y biblioteca | [Windows](desktop/README.md) · [Núcleo y puentes](docs/desarrollo/arquitectura.md) |
| Android | [Compilación, bindings y comprobaciones](devices/README.md) |
| Automatizar el reproductor | [CLI y MCP de Ciacco](cli/README.md) |
| Explorar el código de v5 | [MCP local de desarrollo](docs/desarrollo/flujo.md#navegar-el-código-con-ciacco_v5) |
| Preparar un cambio | [Acuerdos](AGENTS.md) · [Qué documentar](docs/README.md#qué-documentar) · [Verificación](docs/verificacion-v5.md) |
| Evaluar una entrega | [Hoja de ruta](ROADMAP.md) · [Evidencia](docs/verificacion/aceptacion.md) |

v5 usa su propia base de datos y su propio protocolo de sincronización.
El [sitio web](website/README.md) se compila aparte.

[Licencia MIT](LICENSE) · Ciacco es una implementación independiente inspirada en [Dopamine](https://github.com/digimezzo/dopamine).
