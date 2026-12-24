# PowerShell 7, Windows. Use a visible, unobstructed desktop.
param(
    [Parameter(Mandatory)][string[]]$Engines,
    [switch]$Preview
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
Add-Type @'
using System;
using System.Runtime.InteropServices;
using System.Drawing;
public static class ArenaWindow {
    [DllImport("user32")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr value);
    [DllImport("user32")] public static extern bool GetClientRect(IntPtr h, out Rectangle r);
    [DllImport("user32")] public static extern bool ClientToScreen(IntPtr h, ref Point p);
    [DllImport("user32")] public static extern IntPtr WindowFromPoint(Point p);
    [DllImport("user32")] public static extern IntPtr GetAncestor(IntPtr h, int flags);
    [DllImport("user32")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int height, int flags);
}
'@
$out = (New-Item -ItemType Directory -Path (Join-Path $PSScriptRoot "out/$([guid]::NewGuid())")).FullName
Write-Host $out

function Confirm-Client($handle, $width, $height) {
    $rect = [Drawing.Rectangle]::Empty
    $point = [Drawing.Point]::Empty
    if (![ArenaWindow]::GetClientRect($handle, [ref]$rect) -or $rect.Width -ne $width -or
        $rect.Height -ne $height -or ![ArenaWindow]::ClientToScreen($handle, [ref]$point)) {
        throw "Cliente inesperado $rect"
    }
    foreach ($x in 5, [int]($width/2), ($width-5)) {
        foreach ($y in 5, [int]($height/2), ($height-5)) {
            $hit = [ArenaWindow]::WindowFromPoint([Drawing.Point]::new(($point.X+$x), ($point.Y+$y)))
            if ([ArenaWindow]::GetAncestor($hit, 2) -ne $handle) { throw "Ventana cubierta en $x, $y" }
        }
    }
    $point
}

function Get-PhaseSample($process) {
    $process.Refresh()
    $cpu = $process.TotalProcessorTime
    $timer = [Diagnostics.Stopwatch]::StartNew()
    foreach ($i in 1..5) {
        Start-Sleep -Milliseconds 1000
        $null = Confirm-Client $process.MainWindowHandle 1120 700
    }
    $process.Refresh()
    $elapsed = $timer.Elapsed.TotalSeconds
    $privateMiB = $process.PrivateMemorySize64 / 1MB
    $residentMiB = $process.WorkingSet64 / 1MB
    $gpuDedicatedMiB = $null
    $gpuSharedMiB = $null
    try {
        $gpu = @(Get-CimInstance Win32_PerfFormattedData_GPUPerformanceCounters_GPUProcessMemory `
            -Filter "Name LIKE 'pid_$($process.Id)_%'" -ErrorAction Stop)
        if ($gpu.Count -gt 0) {
            $gpuDedicatedMiB = ($gpu | Measure-Object DedicatedUsage -Sum).Sum / 1MB
            $gpuSharedMiB = ($gpu | Measure-Object SharedUsage -Sum).Sum / 1MB
        }
    } catch { }
    [pscustomobject]@{
        cpu = 100 * ($process.TotalProcessorTime - $cpu).TotalSeconds / $elapsed
        privateMiB = $privateMiB
        residentMiB = $residentMiB
        gpuDedicatedMiB = $gpuDedicatedMiB
        gpuSharedMiB = $gpuSharedMiB
    }
}

function Save-Client($hw, $width, $height, $label) {
    $origin = Confirm-Client $hw $width $height
    $bmp = [Drawing.Bitmap]::new($width, $height)
    $g = [Drawing.Graphics]::FromImage($bmp)
    try {
        $g.CopyFromScreen($origin, [Drawing.Point]::Empty, $bmp.Size)
        $null = Confirm-Client $hw $width $height
        $bmp.Save("$out/$label.png", [Drawing.Imaging.ImageFormat]::Png)
    } finally { $g.Dispose(); $bmp.Dispose() }
}

function Get-ExceededLimits($row) {
    if ($row.idlePrivate -gt 64 -or $row.activePrivate -gt 64) { 'private' }
    if ($row.idleResident -gt 80 -or $row.activeResident -gt 80) { 'resident' }
    if ($row.idleCPU -ge 1 -or $row.idleDraws -gt 0) { 'idle' }
    if ($row.activeCPU -gt 35) { 'cpu' }
    if ($row.fps -lt 54 -or $row.p95ms -gt 25) { 'cadence' }
}

function Invoke-Entry($name, $round, $portrait) {
    $exe = Join-Path $PSScriptRoot "target/release/$name.exe"
    $hash = (Get-FileHash -LiteralPath $exe).Hash
    $label = "$name-$round"
    $width, $height = 1120, 700
    $start = [Diagnostics.ProcessStartInfo]::new($exe)
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.RedirectStandardOutput = $true
    if ($portrait) {
        $start.ArgumentList.Add('--portrait')
        $width, $height = 420, 820
        $label += '-portrait'
    }
    $start.ArgumentList.Add('--bench')
    Write-Host "[$(Get-Date -Format T)] $label"
    $p = [Diagnostics.Process]::Start($start)
    try {
        $log = $p.StandardOutput.ReadToEndAsync()
        $timer = [Diagnostics.Stopwatch]::StartNew()
        $rect = [Drawing.Rectangle]::Empty
        do {
            Start-Sleep -Milliseconds 150
            $p.Refresh()
            if ($p.HasExited -or $timer.Elapsed.TotalSeconds -gt 12) { throw "Sin ventana $label" }
        } until ($p.MainWindowHandle -ne [intptr]::Zero -and
            [ArenaWindow]::GetClientRect($p.MainWindowHandle, [ref]$rect) -and
            $rect.Width -eq $width -and $rect.Height -eq $height)
        $hw = $p.MainWindowHandle
        $timer.Restart()
        if (![ArenaWindow]::SetWindowPos($hw, [intptr](-1), 80, 64, 0, 0, 0x11)) { throw 'SetWindowPos' }
        Start-Sleep -Milliseconds 2000
        $null = Confirm-Client $hw $width $height
        if ($Preview) {
            Save-Client $hw $width $height $label
            Start-Sleep -Seconds 12
            Save-Client $hw $width $height "$label-active"
            $null = $p.CloseMainWindow()
            if (!$p.WaitForExit(3000) -or $p.ExitCode) { throw "Cierre $label" }
            return
        }
        $idle = Get-PhaseSample $p
        $idleEnd = $timer.Elapsed.TotalSeconds
        Start-Sleep -Milliseconds 5000
        $activeStart = $timer.Elapsed.TotalSeconds
        $active = Get-PhaseSample $p
        if (!$p.WaitForExit(12000)) { throw "Sin cierre $label" }
        if ($p.ExitCode) { throw "Salida inválida $label, código $($p.ExitCode)" }
        # Rechazar si el arranque desplazaría alguna muestra fuera de su fase.
        $offset = $timer.Elapsed.TotalSeconds - 20
        if ($offset -gt 1.5 -or $offset -lt -1 -or $idleEnd -ge 10+$offset -or $activeStart -le 10+$offset) {
            throw "Desfase del recorrido $label ($offset s)"
        }
        $log.Result | Set-Content "$out/$label.csv"
        $frames = $log.Result | ConvertFrom-Csv
        $moving = @($frames | Where-Object phase -eq active)
        if ($moving.Count -lt 2) { throw "Faltan cuadros $label" }
        $times = for ($i=1; $i -lt $moving.Count; $i++) {
            [double]$moving[$i].elapsed_ms - [double]$moving[$i-1].elapsed_ms
        }
        $sorted = @($times | Sort-Object)
        $record = [pscustomobject]@{
            engine=$name; round=$round; sha256=$hash
            idlePrivate=$idle.privateMiB; idleResident=$idle.residentMiB; idleCPU=$idle.cpu
            idleGpuDedicatedMiB=$idle.gpuDedicatedMiB; idleGpuSharedMiB=$idle.gpuSharedMiB
            activePrivate=$active.privateMiB; activeResident=$active.residentMiB; activeCPU=$active.cpu
            activeGpuDedicatedMiB=$active.gpuDedicatedMiB; activeGpuSharedMiB=$active.gpuSharedMiB
            idleDraws=@($frames | Where-Object { $_.phase -eq 'idle' -and [double]$_.elapsed_ms -gt 2000 }).Count
            fps=$moving.Count/10; p95ms=[math]::Round($sorted[[math]::Ceiling(.95*$sorted.Count)-1], 3)
        }
        $record | Add-Member -NotePropertyName exceeded -NotePropertyValue ((Get-ExceededLimits $record) -join ' ')
        $record | Export-Csv "$out/summary.csv" -Append
        $record | ConvertTo-Json -Compress
    } finally {
        if (!$p.HasExited) { $p.Kill(); $p.WaitForExit() }
        $p.Dispose()
    }
}

$old = [ArenaWindow]::SetThreadDpiAwarenessContext([intptr](-4))
try {
    $rounds = if ($Preview) { 1 } else { 3 }
    foreach ($r in 1..$rounds) {
        for ($j=0; $j -lt $Engines.Count; $j++) {
            $name = $Engines[($j+$r-1) % $Engines.Count]
            if ($name -notmatch '^[a-z0-9-]+$') { throw 'Nombre de motor inválido' }
            try { Invoke-Entry $name $r $false }
            catch {
                if ($Preview) { throw }
                "$name $r $_" | Add-Content "$out/invalid.txt"
                Write-Warning "Ronda inválida. Se repite una vez. $_"
                try { Invoke-Entry $name $r $false }
                catch {
                    "$name $r $_" | Add-Content "$out/invalid.txt"
                    Write-Warning "Sin resultado válido para $name en la ronda $r. $_"
                }
            }
            if ($Preview) { Invoke-Entry $name $r $true }
        }
    }
} finally { $null = [ArenaWindow]::SetThreadDpiAwarenessContext($old) }

if (!$Preview) {
    $medians = Import-Csv "$out/summary.csv" | Group-Object engine | ForEach-Object {
        if ($_.Count -ne 3) { Write-Warning "Serie incompleta $($_.Name)"; return }
        if (($_.Group.sha256 | Sort-Object -Unique).Count -ne 1) { throw 'El binario cambió entre rondas' }
        $row = [ordered]@{engine=$_.Name}
        foreach ($metric in 'idlePrivate','idleResident','idleCPU','idleGpuDedicatedMiB','idleGpuSharedMiB','idleDraws','activePrivate','activeResident','activeCPU','activeGpuDedicatedMiB','activeGpuSharedMiB','fps','p95ms') {
            if ($_.Group[0].PSObject.Properties.Name -notcontains $metric) { continue }
            $values = @($_.Group | ForEach-Object { $_.$metric } |
                Where-Object { $null -ne $_ -and $_ -ne '' } |
                ForEach-Object { [double]$_ } | Sort-Object)
            if ($values.Count -eq 0) { $row[$metric] = $null }
            else { $row[$metric] = $values[[math]::Floor(($values.Count - 1) / 2)] }
        }
        $row.exceeded = (Get-ExceededLimits $row) -join ' '
        [pscustomobject]$row
    }
    $medians | Sort-Object activePrivate,activeCPU | Export-Csv "$out/medians.csv"
}
