# Letras en Windows: búsqueda, instalación y Studio guiado

- **Buscar en LRCLIB** abre resultados de la grabación en una revisión separada. No invoca el alineador, ni prepara modelos, ni sustituye automáticamente la letra guardada. Una coincidencia sincronizada puede abrirse en Studio; las versiones sin tiempos son solo de consulta.
- **Instalar** es una acción explícita junto al trabajo que requiere el motor. Muestra tamaño estimado, ubicación general, estado y cancelación; reutiliza el instalador con sus controles de espacio e integridad. Respeta el acceso a Internet de Ciacco. No reintenta alineación ni reemplaza texto al terminar de instalar.
- **Studio** muestra la línea seleccionada y su intervalo (no una forma de onda). Permite escuchar el fragmento local por separado y fijar o arrastrar las marcas. Los offsets pequeños y comandos de segmentación por palabra siguen en los ajustes de precisión; el editor de texto y la exportación están a mano. Aplicar y exportar no son la misma acción. La exportación no sobreescribe una ruta existente; el flujo de reemplazo conserva el respaldo anterior.
- La prueba de integración usa pistas sintéticas. Los resultados LRCLIB y el estado de descarga se simulan; no prueba una transferencia del motor ni la disponibilidad del servicio en Internet.

## Candidato Studio Guiado 2

- Lanzador aislado: `desktop/build-release/Windows-QA-Studio-Guiado-2/Abrir-Ciacco-QA.cmd`
  (junto a `Probar-Ciacco-con-musica.cmd`). No reemplaza la instalación.
- SHA-256: `1239D5018A7DE7E58500A923EEF79D740E7957C44976802BFE51DA5EB1F7167C`.
- En Lite, sin una letra de referencia, no se ofrece descargar un motor que no la transcribe.
- En Studio a 960 × 620, al abrir ajustes de precisión se muestran los controles
  que antes quedaban abajo. La prueba D3D11 recorrió el ajuste, guardado y respaldo,
  borrador comparado, preescucha y exportación sin reemplazo.
- Arranque y smoke aprobados. Primera corrida Qt completa: 685 aprobadas,
  2 fallos de Ajustes (navegación compacta y volumen de Ambiente), 1 omitida.

## Rangos por palabra

- LRC mejorado ya representa un final con `<01:01.000>hola<01:03.000>`. Si la
  siguiente palabra empieza a 01:04, queda un hueco real de un segundo. Ciacco
  identifica un final inferido por el siguiente inicio: lo aprovecha al
  mostrar karaoke pero no lo guarda como si viniese del archivo.
- Un rango con relleno tiene inicio y fin; un contorno sin relleno no tiene
  fin explícito. Seleccionar una palabra permite fijar/editar su fin,
  arrastrar el marcador derecho y escuchar el fragmento cuando ya tiene las
  dos marcas. Los finales que propone el motor son estimaciones, no mediciones
  confirmadas de voz. Studio no borra fases del audio para ajustar la letra.
- Usar una versión sincronizada guarda los bytes validados de LRCLIB en
  la biblioteca tras confirmación; no requiere motor ni entra a Studio. No
  modifica los sidecars. Se conserva la revisión anterior en la misma
  transacción de SQLite, cuando ya había una letra en la biblioteca.
- Corregir con el motor calcula una propuesta y abre Studio sin guardar.
  Descartar una propuesta ignora su respuesta; no es una promesa de parar
  de inmediato el trabajo nativo. Aplicar sigue siendo una acción separada.

### Candidato Windows-QA-Rangos

- Lanzador: `desktop/build-release/Windows-QA-Rangos/Abrir-Ciacco-QA.cmd`.
  Arranque comprobado en escritorio privado con dos pistas sintéticas y
  un perfil independiente. El perfil real, los archivos de música y los
  candidatos anteriores siguen intactos.
- SHA-256: `A0BD9F943D93D74B7CB7EE2463254F9D07707608630974665A0B7D12D76F385C`.
- Compilación Rust + Qt Release y ocho verificaciones D3D11 de Studio:
  edición y reapertura, fin separado, silencios, preescucha, exportación,
  aplicación directa de una letra simulada, sidecar conservado y respaldo
  de la letra anterior confirmado en la base SQLite temporal.
- No se descargó ni ejecutó el modelo real ni se consultó el servicio LRCLIB
  en Internet para estas pruebas. No es una versión pública.

### Verificación con el motor Lite instalado (mismo candidato)

- Modelo existente del perfil de pruebas Studio-Guiado-2, abierto sin copiar ni
  actualizar el caché. Perfil distinto y sin Internet; 2 WAV de voz SAPI
  sintética, 8 palabras cada uno, con respiraciones y pausas controladas.
- En español e inglés Studio se abrió después de la respuesta real, con 8/8
  intervalos. SQLite seguía con cero letras escritas cuando había propuesta.
  Solo tras aplicar la segunda propuesta apareció una fila; los WAV y .lrc de
  referencia siguieron idénticos.
- Comparación orientativa con un umbral energético de 10 ms: mediana de error
  de inicio 40 ms ES / 18 ms EN; fin 54 ms ES / 80 ms EN. Un final en inglés
  quedó 1066 ms tarde («close»).
  Es una prueba corta de voz hablada, no una medición de canto.

La revisión independiente del QML **actual** del inicio guiado pasó 12
comprobaciones D3D11 con servicios simulados, incluida activación y
revocación por ratón después del render y aceptación mediante teclado.
No se instaló ni ejecutó ningún proveedor, y no se reemplazó el ejecutable
Rangos con los cambios posteriores del módulo de plugins.
