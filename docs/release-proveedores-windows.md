# Ciacco v5 · Release local de Windows

Candidata local, no una nueva etiqueta de versión ni una release pública.
Prueba en un perfil separado con `Abrir-Ciacco.cmd`; no reemplaza tu instalación.

## Alcance

- **Descubrir plugins** carga el catálogo configurado de Ciacco sin pegar
  URLs. Buscar, instalar y activar son acciones separadas. El catálogo puede
  existir vacío; las fuentes instaladas se gestionan por separado.
- **Inicio y Buscar** reúnen música local y fuentes activas. Los resultados
  indican su origen; no se copian pistas remotas a la biblioteca al buscar.
- **Integrar un proveedor**: [guía rápida y ejemplos](proveedores-instalables-v5.md)
  y [contrato de llamadas](plugins.md). El host admite JS y HTTP. El proveedor
  debe entregar una URL de audio reproducible; Ciacco maneja cola y motor.

## Límites y fallos a reconocer

- El descriptor público de YouTube Music aún necesita un servicio externo:
  **esta entrega no instala ni ejecuta su servicio y no prueba su audio**.
  Descubrir un proveedor o ver «Instalado» no significa que responda.
- Si una fuente falla o no tiene red, los archivos locales y las demás fuentes
  siguen disponibles. Si tampoco hay caché de catálogo, no se pueden descubrir
  entradas remotas hasta recuperar la conexión.
- Si el ZIP no coincide con el catálogo, se debe rechazar antes de activarlo.
  El host no descarga actualizaciones por su cuenta.
- El seek de audio remoto requiere que el origen soporte rangos.
- Regresión anterior conocida al ejecutar el test de Inicio: la expectativa
  de la vista previa de letras cuenta seis líneas y la vista presenta cinco.
  No confundir ese fallo de la prueba con una pista remota sin letra.
- No incluye despliegue de Android, publicación, ni prueba de cuentas reales.
