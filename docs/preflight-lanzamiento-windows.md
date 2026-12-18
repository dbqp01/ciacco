# Ciacco v5: decisión de lanzamiento de Windows

Los instaladores de muestra mencionados a continuación se eliminaron durante la
limpieza del espacio de trabajo. Los hashes y resultados se conservan como
registro histórico; las rutas de esos instaladores ya no están disponibles.

**No publicar esta candidata como estable.** Es la compilación local de
`5.0.0-alpha.1`; no se cambió de versión ni se generó etiqueta.

## Candidata verificada

- Instalador: `target/Ciacco_5.0.0-alpha.1_x64-features-setup.exe`.
- SHA-256: `8eededca3889be988080fb5fff4ad45944dc21c872d63db6b798549cc925dd11`.
  Su archivo `.sha256` está junto al instalador. Authenticode: sin firma.
- La extracción NSIS pasó la comprobación de integridad. El ejecutable extraído
  coincide byte por byte con Release y con el portable probado con el perfil real.
  También están la plataforma Qt de Windows y las licencias del decodificador Opus.
  El ejecutable extraído pasó el smoke con perfil temporal y sin DLL de desarrollo
  en PATH. Extraer no equivale a instalar.
- En el perfil real se comprobó la búsqueda, la cola, reproducción y pausa de FLAC,
  y salto desde una letra LRC sincronizada. Se conservaron biblioteca, cola y ajustes.

- Segunda pasada local: CTest 3/3 (arranque, interfaz y smoke). El actualizador
  pasó sus 3 tests (versiones, elección de paquete y rechazo de manipulación
  de manifiestos). Esto no ejecuta una actualización entre versiones.

## Prueba real del instalador en el equipo de desarrollo

Se usó una ruta de instalación temporal, sin una instalación v5 ni un acceso
directo v5 previo que sustituir. NSIS instaló la primera compilación, la
candidata la sobrescribió y ambas abrieron con perfiles de prueba. Los hashes de
los ejecutables confirman que son builds distintos; ambas declaran
`5.0.0-alpha.1`, por lo que no se validó un cambio de versión semántico.

Se comprobó el registro por usuario y que el acceso directo apunta a la copia
temporal. El desinstalador retiró ambos y los binarios; conservó el archivo
ajeno adentro de la ruta, la base y ajustes de prueba, y los archivos de audio,
LRC y lista. Los ocho archivos críticos de los perfiles reales v4/v5 mantienen
sus hashes. Esto no sustituye el ensayo en Windows limpio ni la firma.

Además, el ejecutable anterior indexó un WAV sintético, y el candidato
abrió ese mismo perfil con la base íntegra y el mismo identificador de pista.
El WAV, LRC y M3U8 conservaron sus hashes.

## Prueba de aceptación pendiente en Windows desechable

Usar una VM limpia sin Qt ni herramientas de desarrollo. Mantener una instantánea
por escenario y medios sintéticos. No usar la instalación o cuentas personales.

1. **Primera instalación:** instalar como usuario normal; verificar acceso directo,
   versión en Aplicaciones instaladas, arranque, búsqueda local, audio y letra.
2. **Coexistencia con 4.6.2:** sembrar una biblioteca, una lista y un marcador de
   perfil en v4. Instalar v5, arrancar ambas por separado y confirmar que v4 sigue
   arrancando y sus datos no cambiaron. v5 no importa automáticamente la base de v4.
3. **Actualización desde una v5 anterior:** instalar la compilación anterior en
   un snapshot, guardar ajustes, una cola con pista repetida, una lista y un
   LRC. Instalar la nueva v5 y comprobar que se conservan datos y selección.
   Reinstalar el mismo instalador no sustituye esta prueba entre versiones.
4. **Desinstalación y vuelta atrás:** ejecutar la desinstalación real de v5.
   Comprobar que desaparecen sus binarios, acceso directo y registro, y quedan
   intactos los originales, las listas, el perfil y v4. Validar el retorno a la
   versión anterior con una copia del perfil, sin abrir una base más nueva a ciegas.
5. **Artefacto público:** preparar el flujo nativo, firmar con una identidad de
   distribución aprobada y verificar Authenticode y sellado de tiempo sobre el
   instalador final. Recalcular SHA-256 después de firmar y repetir los gates
   con esa distribución. El flujo Tauri de v4 no sirve para publicar v5.
6. **Recorrido Windows:** en el equipo de prueba cambiar la salida realmente,
   probar una pista dañada, apagar Internet durante uso local, minimizar y
   reabrir con Sinestesia, y recorrer inicio, foco y Narrator.
7. **Fuentes:** verificar al menos un proveedor musical real de extremo a
   extremo antes de anunciarlo; los proveedores de prueba no acreditan una
   cuenta o servicio real. Android tiene sus propios criterios y no es parte
   del lanzamiento Windows.

Notas de la candidata: Opus local, comparación de versiones de letras y
exportación de una copia LRC, y control de Internet que conserva biblioteca y
cola locales. No anunciar exportación TTML, compatibilidad WMA, ni conectores
que no hayan pasado la prueba real.

## Candidata Veladura (16 dic 2026, Windows 11)

La reconstrucción incremental del árbol Release de `fc45b58f` más cambios locales
conserva el ejecutable probado de Veladura: SHA-256
`0f15e197bbbbd5c41e428cd70d097bed8954a4d640aad4bb68a6085c4f231d72`.
No incluye el Jam TLS experimental. Android no participa en esta entrega.

- **Probar sin instalar**: `desktop/build-release/Windows-QA-Veladura/Probar-Ciacco-con-musica.cmd`.
  Usa dependencias Qt de Windows-QA-Estrofa y un perfil independiente. La carpeta
  Musica QA contiene dos pistas WAV sintéticas y sus LRC. Probar el sonido y la
  transición, los versos al buscar por posición (normal y compacto), y la cola
  al cerrar y reabrir. No edita tu biblioteca real.
- **Instalador QA**: `target/Ciacco_5.0.0-alpha.1_x64-veladura-qa-setup.exe`.
  SHA-256 `e9f47d833f0d38d6358bdc80aedee1866ead394fda5428d1b73453eebc4fb583`;
  también en el archivo contiguo .sha256. Sin firma. NSIS 3.13 verificado
  antes de empacar; prueba estructural del instalador con 7-Zip exitosa.
- **Gates locales**: CTest 3/3 (arranque, interfaz, smoke); 93 controles QML;
  formato Rust aprobado y 84 tests de audio + 38 de letras en las suites
  Rust disponibles. No se repitió todo M1.
- **Instalación en el host**: instalé en una ruta temporal la candidata Features
  anterior, la actualicé a Veladura y arranqué ambos ejecutables con Qt fuera de
  PATH y perfil aislado. Verifiqué SHA del binario instalado, plataforma Qt,
  registro/acceso, 19 capturas y desinstalación; se preservaron el marcador
  ajeno, ajustes y WAV/LRC. La entrada registrada de v4.6.2 no cambió.
  Ambas compilaciones dicen alpha.1; no es un ensayo de salto de versión ni
  de rollback semántico.
- **Sigue sin ser publicable como estable**: falta Windows limpio con el
  instalador firmado y una v5 distinta para verificar actualización/retorno.
  No hay certificado de firma de código en los almacenes locales consultados;
  no se intentó emitir, comprar o usar una clave. El pase automatizado no
  acredita escucha humana, cambio físico de salida, Narrator, todas las
  escalas, recorrido largo de rendimiento ni proveedores reales. No anunciar
  estos últimos mientras no haya evidencia. No se etiquetó ni publicó nada.
