# Validación local de la maqueta. No abre el perfil del reproductor.
$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
try {
    cargo fmt -- --check
    if ($LASTEXITCODE) { throw 'rustfmt' }
    cargo clippy --release --locked --all-targets -- -D warnings
    if ($LASTEXITCODE) { throw 'Clippy' }
    cargo test --release --locked
    if ($LASTEXITCODE) { throw 'Pruebas' }
    $build = cargo build --release --locked --message-format=json-render-diagnostics
    if ($LASTEXITCODE) { throw 'Compilación' }
    $exe = ($build | ConvertFrom-Json | Where-Object {
        $_.reason -eq 'compiler-artifact' -and $_.target.name -eq 'ciacco-mock'
    }).executable
    Get-FileHash -LiteralPath $exe | Format-List Path, Hash
    Add-Type -AssemblyName System.Drawing
    $out = Join-Path $env:TEMP "ciacco-mock-$([guid]::NewGuid())"
    foreach ($layout in 'horizontal', 'vertical') {
        $dir = New-Item -ItemType Directory -Path (Join-Path $out $layout)
        $options = @('--capture')
        if ($layout -eq 'vertical') { $options += '--portrait' }
        $process = Start-Process -FilePath $exe -ArgumentList $options -WorkingDirectory $dir.FullName -Wait -PassThru -WindowStyle Hidden
        if ($process.ExitCode) { throw "Captura $layout" }
        $png = Join-Path $dir.FullName 'ciacco-mock.png'
        $image = [System.Drawing.Image]::FromFile($png)
        try {
            if ($image.Width -eq $image.Height -or
                (($image.Width -gt $image.Height) -ne ($layout -eq 'horizontal'))) {
                throw "Orientación inesperada en $png"
            }
            "$($image.Width) x $($image.Height)  $png"
        } finally { $image.Dispose() }
    }
} finally { Pop-Location }
