# Ciacco v5 · Hoja de ruta

La prioridad es Windows x64. La biblioteca y la reproducción local deben funcionar sin cuentas ni conexión. Consulta los [cambios integrados](docs/cambios.md) y la [aceptación por plataforma](docs/verificacion/aceptacion.md).

## Antes de distribuir Windows

Sigue los [modos de verificación](docs/verificacion-v5.md) en este orden de prioridad. Registra la revisión, el entorno y los resultados de cada recorrido.

| Prioridad | Recorrido que debe sobrevivir | Comprobación |
|---|---|---|
| Integridad | Indexar, retirar una unidad, cancelar y volver a abrir. Conservar originales, favoritos, listas, borradores y cola con repeticiones. | M1, M2 y prueba de recuperación con perfil temporal |
| Reproducción | Buscar, reproducir, pausar, saltar a un verso, cambiar salida, llegar al final y recuperar la sesión. Probar pista defectuosa y pérdida de red. | M1, M2 y M4 con salida física |
| Interfaz | Comparar ventana amplia y compacta, teclado, lector de pantalla, texto largo, dos temas y movimiento reducido. | M2 y M4 según la [matriz visual](docs/producto/diseno.md#revisión-por-pantalla) |
| Servicios opcionales | Comprobar permisos denegados, reintento, desconexión y disponibilidad local. Distinguir proveedor simulado, cuenta real y escucha efectiva. | M6 para modelos y M8 para fuentes, según el contrato ofrecido |
| Rendimiento | Medir el ejecutable Release visible con los efectos de entrega, en reposo y bajo carga. | M9 y [protocolo del escritorio real](bench/README.md#medir-la-memoria-del-escritorio-real-en-windows) |
| Distribución | Verificar dependencias, firma, instalación limpia, coexistencia con v4, actualización entre versiones distintas y retorno. | M5 y [ensayo en Windows desechable](docs/verificacion/distribucion.md#pendiente-para-una-distribución) |

## Alcance y decisiones pendientes

- **Biblioteca y letras.** Probar filtros, listas largas y recuperación tras una interrupción. Comparar versiones de una letra, editar tiempos por línea y palabra en Studio, deshacer, exportar y reabrir sin perder el original. Quedan por decidir la segunda fuente además de LRCLIB y el alcance de la transcripción desde audio.
- **Fuentes.** Validar por separado cuenta, importación paginada, reproducción integrada y descargas permitidas. Una lista importada conserva referencias. Exigir consentimiento independiente para escritura remota. Respetar los límites de sesión del [proveedor](docs/integraciones/plugins.md).
- **Red.** La sincronización se limita a la red local. No exponer el servidor HTTP a Internet. La [sala compartida](docs/desarrollo/sala-lan.md) sigue en laboratorio.
- **Entrega.** El [CI nativo](.github/workflows/ci.yml) bloquea la publicación automática. Repetir las pruebas sobre el instalador firmado en Windows limpio y conservar los datos de instalaciones anteriores.
- **Android.** [Comparte el núcleo](devices/README.md) y requiere aceptación independiente en dispositivo físico.
