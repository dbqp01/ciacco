# Rendimiento en Windows

Las mediciones de Qt que siguen son líneas base históricas. Para el escritorio Rust actual, ejecutar [measure.ps1](../../crates/desktop-ui/measure.ps1) tal como se explica en su [README](../../crates/desktop-ui/README.md). No comparar perfiles, GPU, DPI o escenarios distintos como un delta controlado.

Las mediciones son evidencia histórica, no garantías del estado actual. Para repetirlas y comparar variantes usa el [protocolo del banco](../../bench/README.md); registra commit, cambios locales, binario, perfil, backend, escala y condiciones. Usa Release y compara recorridos equivalentes. El banco no sustituye las [pruebas de correctitud](../verificacion-v5.md).

[Línea base Release de la Ola 2](rendimiento-ola2.md) y [comparación con la Ola 5](rendimiento-ola5.md): tres rondas por corte, misma biblioteca de 416 pistas. En `b117be9a` el p95 del scroll siguió en 9 ms, pero la CPU del equipo dedicada a Ciacco pasó de 4,20 % a 5,10 % de mediana. Los rangos de CPU no se solapan; las rondas no aíslan la causa. Los tiempos de escritura de portadas no miden cuándo se ven en pantalla.

La [investigación de la Ola 6](rendimiento-ola6.md) distingue la comparación histórica de las rondas alternadas en la misma sesión. Incluye los controles de instrumentación del scroll y de navegación rápida entre artistas.

La [Ola 13](rendimiento-ola13.md) mide el catálogo local nativo con 416 y 4.992 pistas, el coste V4/JSON y los picos de CPU durante reproducción y navegación, con sus límites.

La [Ola 14](rendimiento-ola14.md) verifica los tres cortes nativos/incrementales y atribuye el pico de Inicio mediante controles de navegación y una traza QML; la corrección causal queda pendiente.

## Memoria

En Windows 11, Qt 6.12.1 y D3D11, a 1536 × 816 lógicos y 125 %, con 416 FLAC y 104 portadas, el recorrido Release de referencia (`69dd6c1a`) midió memoria privada comprometida: Inicio 248 MiB, paso por Cola mediana 487 y pico 503 MiB, regreso a Inicio en pausa 423 MiB. Sin portadas terminó en 381 MiB; con Sinestesia apagada, 423 MiB. El máximo corresponde al recorrido acumulado, no a Cola por sí sola. El residente y la VRAM se miden por separado.

Una atribución posterior, con transporte pausado, rutas independientes y muestras cada 150 ms, registró retención privada a 60 s: Biblioteca +73,9 MiB, pestañas de Ajustes +36 MiB, Reproduciendo +22,5 MiB, Géneros +22 MiB y Cola +5,5 MiB. Abrir Ajustes desde Inicio sin cambiar pestañas recuperó casi todo a 60 s. Diez ciclos de Álbumes y Reproduciendo mostraron mesetas en esas pruebas; esto no descarta fugas en otros recorridos. El coste de vistas y superficies requiere más atribución antes de cambiar el diseño.

Los objetivos propuestos, sujetos a comprobación, son ≤300 MiB privados al volver a Inicio en pausa y ≤400 MiB de pico en el mismo recorrido; priorizar una recuperación repetible de al menos 50 MiB. No son compromisos de producto.

## Respuesta de interfaz

En Windows 11, Qt 6.12.1, D3D11 y perfiles sintéticos, una comparación con 420 pistas midió Géneros: primer cuadro 300→79 ms, contenido listo 623 ms; Ajustes: 253→62 ms y contenido listo 225 ms. Primer cuadro y contenido completo son métricas distintas. La prueba no mide latencia física ni acredita que todas las miniaturas estén listas.

Otra comparación con 504 WAV y 72 álbumes midió la mediana de segundo clic en ráfaga hasta contenido: 263→188 ms en ventana amplia y 322→118 ms en compacta. Hubo pocas muestras; Géneros en frío siguió pendiente. El pico privado de Qt Test bajó unos 56 y 52 MiB respectivamente, no equivale a memoria en reposo.

## Próximas comprobaciones

- Repetir el recorrido integrado con una línea base emparejada y separar construcción de tarjetas y efectos en Ajustes → Biblioteca. Medir duración y frecuencia del pico, retención y ciclos.
- Atribuir recursos con trazas y controles aislados antes de aplicar cambios; conservar aspecto, transiciones y reproducción. No confundir reducción de residente por paginación con recuperación de memoria privada.
- Repetir Géneros en frío y comparar contenido listo, primer cuadro y respuesta al clic con más muestras y tamaños. Verificar visualmente las variantes a distintas escalas.
- Comprobar reproducción y experiencia humana en hardware real según [aceptación](aceptacion.md). Consulta el [plan general](../../ROADMAP.md) y el [índice](../README.md).

## Presupuestos de rendimiento

Son metas de producto. Informar por separado los resultados medidos y el entorno.

| Entorno | Tramo animado estable | p95 de cuadro | Reposo |
|---|---|---|---|
| Windows a 144 Hz | 143–144 fps | ≤ 7,9 ms | ≤ 2 fps y CPU total < 0,5 % |
| Android a 60 Hz | 60 fps | < 16,7 ms | 0–1 fps y CPU < 0,5 % |

En Windows informa `PrivateUsage`, conjunto residente y memoria de GPU por
separado. En Android usa PMF (`RssAnon + swap`) en dispositivo físico arm64,
con objetivo orientativo de 150–200 MB. Distingue carga inicial, interacción,
animación sostenida y reposo. Repite el mismo recorrido tres veces en Release.
Una prueba sin efectos o con la ventana oculta solo sirve para diagnóstico.
