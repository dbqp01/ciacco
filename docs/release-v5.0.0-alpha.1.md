# Ciacco v5.0.0-alpha.1 (local)

Corte local del escritorio nativo Qt/QML sobre la revisión verificada
`76d7b50`. Incluye Colección, rueda consistente y búsqueda sin perder el foco,
fichas de artistas con identidad verificada y protección de las letras locales.
Sinestesia Bokeh usa RHI nativo con recuperación del último cuadro y alternativa
Software. El parser experimental Lyricsfile de LRCLIB no forma parte del corte.

Los paquetes Rust del producto usan SemVer `5.0.0-alpha.1`; el escritorio toma
su etiqueta visible de `core_version()`. CMake conserva `5.0.0` como versión
numérica y los módulos QML, la versión del CLI y el protocolo no se renombran.

Es un tag local de código, no una publicación. El portátil de prueba ya
validado sigue siendo el de `76d7b50`; no se recompiló ni se renombró como
Alpha 1. Una compilación posterior a partir del tag mostrará la nueva versión.
