# Sitio de Ciacco

El sitio de presentación es una aplicación Astro estática independiente.
Usa [su propio manifiesto](package.json) y [lockfile de npm](package-lock.json).
El `package.json` de la raíz corresponde al cliente Tauri de referencia.

## Desarrollo local

Desde la raíz del repositorio, usa Node.js 22.23.4 o posterior y npm 9.6.5
o posterior, según la entrada de Astro en el lockfile.

```powershell
Set-Location website
npm ci
npm run dev
```

Detén el servidor con Ctrl+C. En el mismo directorio, `npm run build` genera
`dist/` y `npm run preview` sirve la compilación local. El manifiesto actual
solo declara `dev`, `build` y `preview`. Falta incorporar `@astrojs/check` y
TypeScript como herramientas directas de desarrollo para poder ejecutar
`astro check` de forma reproducible. El build por sí solo no acredita tipos.

## Cómo repetir la revisión de tipos sin tocar el proyecto

Desde la **raíz** del repositorio, esta prueba exporta solo el sitio de
`HEAD` a una carpeta nueva de Windows. Los cambios locales sin confirmar se
quedan fuera. La copia instala las dos herramientas de diagnóstico y usa su
propia configuración. Así se evita que Astro encuentre el [tsconfig de
Svelte](../tsconfig.json) de la raíz y analice el cliente 4.6.2.

```powershell
$prueba = Join-Path $env:TEMP ("ciacco-web-" + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $prueba | Out-Null
git archive --format=zip --output="$prueba/site.zip" HEAD website
if ($LASTEXITCODE) { throw 'No se pudo exportar el sitio' }
Expand-Archive -LiteralPath "$prueba/site.zip" -DestinationPath $prueba
Push-Location -LiteralPath "$prueba/website"
try {
    npm ci --no-audit --no-fund
    if ($LASTEXITCODE) { throw 'Falló npm ci' }
    npm run build
    if ($LASTEXITCODE) { throw 'Falló la compilación del sitio' }
    npm install --save-dev --save-exact --ignore-scripts --no-audit --no-fund '@astrojs/check@0.9.12' 'typescript@5.9.3'
    if ($LASTEXITCODE) { throw 'No se pudieron preparar las herramientas de diagnóstico' }
    $config = '{"extends":"astro/tsconfigs/base","include":[".astro/types.d.ts","src/**/*"],"exclude":["dist","node_modules"]}'
    [IO.File]::WriteAllText((Join-Path $PWD 'tsconfig.qa.json'), $config)
    & '.\node_modules\.bin\astro.cmd' check --tsconfig ./tsconfig.qa.json
    if ($LASTEXITCODE) { throw 'Falló la revisión de tipos del sitio' }
} finally {
    Pop-Location
}
```

El build utiliza el lockfile original. La comprobación posterior es un
diagnóstico separado. Revisa que los mensajes apunten a `website/src/`.
Si el proyecto adopta estas herramientas, debe fijarlas junto con la
configuración propia del sitio. La carpeta temporal queda en `$prueba`.

## Dónde editar

- [Página principal](src/pages/index.astro) y [plantilla](src/layouts/Base.astro).
- [Componentes](src/components), [datos de muestra](src/data/tracks.js), [estilos](src/styles) y [scripts](src/scripts).
- [Recursos estáticos](public/assets) y [configuración](astro.config.mjs). El dominio `ciacco.example` es un marcador.

Al actualizar el sitio, revisa navegación por teclado, contenido sin animación,
movimiento reducido, diseños estrechos y enlaces de descarga. Contrasta las
promesas con la [versión que representan](../docs/README.md). La web no empaqueta
el escritorio ni el APK.
