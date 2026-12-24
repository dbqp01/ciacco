# Mide el prototipo Rust integrado con un perfil preparado.
# Crea copias nuevas bajo out/; nunca modifica el perfil recibido.
param(
    [Parameter(Mandatory)][string]$Executable,
    [Parameter(Mandatory)][string]$Profile,
    [ValidateRange(1, 10)][int]$Rounds = 3,
    [uint32]$Width = 1920,
    [uint32]$Height = 1080,
    [int]$CacheBudgetMiB = 24,
    [int]$ExpectedTracks = 0,
    [int]$ExpectedMinCovers = 0,
    [ValidateRange(1, 240)][int]$Fps = 60,
    [ValidateSet('off','bokeh','lava','rorschach')][string]$Effect = 'off',
    [ValidateSet('synced','static')][string]$EffectSync = 'synced',
    [ValidateRange(-1, 1)][double]$OutputVolume = -1,
    [ValidateRange(1, 1000)][double]$MeterGain = 1,
    [switch]$FullCoverCache,
    [switch]$Capture,
    [switch]$NoAudio,
    [switch]$ViewsTour,
    [switch]$PurgeProfile,
    [int]$TimeoutSeconds = 90
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
if (-not ('IntegratedWindow' -as [type])) {
Add-Type @'
using System;
using System.Runtime.InteropServices;
using System.Drawing;
public static class IntegratedWindow {
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int cx, int cy, uint flags);
    [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out Rectangle r);
    [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr value);
}
'@
}
$exe = (Resolve-Path -LiteralPath $Executable).Path
$template = (Resolve-Path -LiteralPath $Profile).Path
$root = Join-Path $PSScriptRoot ("out/integrated-" + [guid]::NewGuid().ToString('N'))
$null = New-Item -ItemType Directory -Path $root
Write-Host $root
$effectiveTimeout = if ($ViewsTour) { [Math]::Max($TimeoutSeconds, 150) } else { $TimeoutSeconds }
$oldDpi = [IntegratedWindow]::SetThreadDpiAwarenessContext([intptr](-4))

function Get-Gpu([int]$ProcessId) {
    try {
        $gpu = @(Get-CimInstance Win32_PerfFormattedData_GPUPerformanceCounters_GPUProcessMemory `
            -Filter "Name LIKE 'pid_${ProcessId}_%'" -ErrorAction Stop)
        if ($gpu.Count -eq 0) { return @($null, $null) }
        return @((($gpu | Measure-Object DedicatedUsage -Sum).Sum / 1MB),
                 (($gpu | Measure-Object SharedUsage -Sum).Sum / 1MB))
    } catch {
        return @($null, $null)
    }
}

$warm = [Diagnostics.Stopwatch]::StartNew()
$null = Get-Gpu $PID
Write-Host "WMI GPU warm-up $($warm.ElapsedMilliseconds) ms"

function Save-Screen([string]$Path, [int]$Width, [int]$Height) {
    $bitmap = [Drawing.Bitmap]::new($Width, $Height)
    $graphics = [Drawing.Graphics]::FromImage($bitmap)
    try {
        $graphics.CopyFromScreen([Drawing.Point]::Empty, [Drawing.Point]::Empty, $bitmap.Size)
        $bitmap.Save($Path, [Drawing.Imaging.ImageFormat]::Png)
    } finally {
        $graphics.Dispose()
        $bitmap.Dispose()
    }
}

try {
    foreach ($round in 1..$Rounds) {
        $roundDir = Join-Path $root "round-$round-$([guid]::NewGuid().ToString('N').Substring(0,8))"
        $profileDir = Join-Path $roundDir 'profile'
        $null = New-Item -ItemType Directory -Path $roundDir
        Copy-Item -LiteralPath $template -Destination $profileDir -Recurse
        foreach ($name in @('agent.json', 'v5-session.json', '.ciacco-profile.lock',
                            '.ciacco-desktop-v5.lock', '.qa-frame-count.json')) {
            $stale = Join-Path $profileDir $name
            if (Test-Path -LiteralPath $stale) { [IO.File]::Delete($stale) }
        }
        if ($OutputVolume -ge 0) {
            $settingsPath = Join-Path $profileDir 'v5-settings.json'
            $settings = if (Test-Path -LiteralPath $settingsPath) {
                Get-Content -LiteralPath $settingsPath -Raw | ConvertFrom-Json
            } else {
                [pscustomobject]@{}
            }
            $settings | Add-Member -NotePropertyName volume -NotePropertyValue $OutputVolume -Force
            $settings | ConvertTo-Json -Depth 20 | Set-Content -LiteralPath $settingsPath -Encoding utf8
        }
        $captures = Join-Path $roundDir 'captures'
        if ($Capture) { $null = New-Item -ItemType Directory -Path $captures }
        $startArgs = @('--profile', $profileDir, '--out', $roundDir, '--bench',
            '--width', "$Width", '--height', "$Height", '--borderless',
            '--cache-budget-mib', "$CacheBudgetMiB", '--fps', "$Fps",
            '--effect', $Effect, '--effect-sync', $EffectSync,
            '--meter-gain', $MeterGain.ToString([Globalization.CultureInfo]::InvariantCulture))
        if ($FullCoverCache) { $startArgs += '--full-cover-cache' }
        if ($NoAudio) { $startArgs += '--no-audio' }
        if ($ViewsTour) { $startArgs += '--views-tour' }
        $outLog = Join-Path $roundDir 'stdout.log'
        $errLog = Join-Path $roundDir 'stderr.log'
        Write-Host "[$(Get-Date -Format T)] round $round"
        $process = Start-Process -FilePath $exe -ArgumentList $startArgs -WorkingDirectory $PSScriptRoot `
            -PassThru -RedirectStandardOutput $outLog -RedirectStandardError $errLog
        $probePath = Join-Path $roundDir 'probe.json'
        $sw = [Diagnostics.Stopwatch]::StartNew()
        $rows = [Collections.Generic.List[object]]::new()
        $lastGpu = -100.0
        $hwnd = [intptr]::Zero
        $captured = @{}
        $phaseFirstSeen = @{}
        $sizeOk = $false
        try {
            while (-not $process.HasExited -and $sw.Elapsed.TotalSeconds -lt $effectiveTimeout) {
                Start-Sleep -Milliseconds 250
                try { $process.Refresh() } catch { break }
                if ($process.HasExited) { break }
                if ($hwnd -eq [intptr]::Zero -and $process.MainWindowHandle -ne [intptr]::Zero) {
                    $hwnd = $process.MainWindowHandle
                    $null = [IntegratedWindow]::SetWindowPos($hwnd, [intptr](-1), 0, 0, 0, 0, 0x13)
                    $rect = [Drawing.Rectangle]::Empty
                    $sizeOk = [IntegratedWindow]::GetClientRect($hwnd, [ref]$rect) -and
                              $rect.Width -eq $Width -and $rect.Height -eq $Height
                }
                $probe = $null
                try { $probe = Get-Content -LiteralPath $probePath -Raw -ErrorAction Stop | ConvertFrom-Json } catch { }
                if ($null -eq $probe) { continue }
                $phase = [string]$probe.phase
                if (-not $phaseFirstSeen.ContainsKey($phase)) { $phaseFirstSeen[$phase] = $sw.Elapsed.TotalMilliseconds }
                $gd = $null
                $gs = $null
                if ($sw.Elapsed.TotalSeconds -ge $lastGpu + 1.5) {
                    $lastGpu = $sw.Elapsed.TotalSeconds
                    $gpuValues = Get-Gpu $process.Id
                    $gd = $gpuValues[0]
                    $gs = $gpuValues[1]
                }
                $process.Refresh()
                if ($process.HasExited -or $process.PrivateMemorySize64 -le 0) { break }
                $rows.Add([pscustomobject]@{
                    elapsedMs = [math]::Round($sw.Elapsed.TotalMilliseconds, 1)
                    phase = $phase
                    view = [string]$probe.view
                    phaseMs = if ($phaseFirstSeen.ContainsKey($phase)) {
                        [math]::Round($sw.Elapsed.TotalMilliseconds - $phaseFirstSeen[$phase], 1)
                    } else { 0 }
                    frames = [int64]$probe.frames
                    rows = [int]$probe.rows
                    artists = [int]$probe.artists
                    albums = [int]$probe.albums
                    coversRequested = [int]$probe.coversRequested
                    coversLoaded = [int]$probe.coversLoaded
                    coversFailed = [int]$probe.coversFailed
                    textureCount = [int]$probe.textureCount
                    textureBytes = [int64]$probe.textureBytes
                    privateMiB = $process.PrivateMemorySize64 / 1MB
                    residentMiB = $process.WorkingSet64 / 1MB
                    cpuMs = $process.TotalProcessorTime.TotalMilliseconds
                    gpuDedicatedMiB = $gd
                    gpuSharedMiB = $gs
                    lastDrawUs = [int64]$probe.lastDrawUs
                    playing = [bool]$probe.playing
                    paused = [bool]$probe.paused
                    positionMs = [int64]$probe.positionMs
                    lyricsLines = [int]$probe.lyricsLines
                    scrollY = [double]$probe.scrollY
                    fullCoverBytes = [int64]$probe.fullCoverBytes
                    effect = [string]$probe.effect
                    effectSync = [string]$probe.effectSync
                    effectState = [string]$probe.effectState
                    effectUpdates = [int64]$probe.effectUpdates
                    effectRenderUsLast = [int64]$probe.effectRenderUsLast
                    effectRenderUsAvg = [int64]$probe.effectRenderUsAvg
                    effectRenderUsMax = [int64]$probe.effectRenderUsMax
                    effectOrbs = [int]$probe.effectOrbs
                    frameP95Us = [int64]$probe.frameP95Us
                    frameMaxUs = [int64]$probe.frameMaxUs
                    frameMeanUs = [int64]$probe.frameMeanUs
                    drawP95Us = [int64]$probe.drawP95Us
                    audioLevel = [math]::Max([double]$probe.audioLow, [math]::Max([double]$probe.audioMid,
                                 [math]::Max([double]$probe.audioHigh, [double]$probe.audioKick)))
                    audioLow = [double]$probe.audioLow
                    audioMid = [double]$probe.audioMid
                    audioHigh = [double]$probe.audioHigh
                    audioKick = [double]$probe.audioKick
                    audioTransient = [double]$probe.audioTransient
                    audioCentroid = [double]$probe.audioCentroid
                })
                if ($Capture) {
                    $phaseMs = $phaseFirstSeen.ContainsKey($phase) ?
                        ($sw.Elapsed.TotalMilliseconds - $phaseFirstSeen[$phase]) : 0
                    $want = switch ($phase) {
                        'library-idle' { 1600 }
                        'library-scroll' { 5200 }
                        'now-playing' { 5200 }
                        'paused' { 1200 }
                        'view-home' { 1200 }
                        'view-albums' { 1200 }
                        'view-artists' { 1200 }
                        'view-search' { 1200 }
                        'view-queue' { 1200 }
                        'view-equalizer' { 1200 }
                        'view-settings' { 1200 }
                        'view-studio' { 1200 }
                        'views-retained-10' { 5000 }
                        'views-retained-60' { 30000 }
                        default { $null }
                    }
                    if ($null -ne $want -and -not $captured.ContainsKey($phase) -and $phaseMs -ge $want) {
                        Save-Screen (Join-Path $captures "$phase.png") $Width $Height
                        $captured[$phase] = $true
                    }
                }
            }
            if (-not $process.HasExited) {
                try { $process.Kill() } catch { }
                $process.WaitForExit()
                throw "Timeout del prototipo en ronda $round"
            }
            if ($process.ExitCode -ne 0) { throw "Salida $($process.ExitCode) en ronda $round" }
        } finally {
            if (-not $process.HasExited) {
                try { $process.Kill() } catch { }
                $process.WaitForExit()
            }
            if ($PurgeProfile -and (Test-Path -LiteralPath $profileDir)) {
                $resolvedRound = (Resolve-Path -LiteralPath $roundDir).Path
                $resolvedProfile = (Resolve-Path -LiteralPath $profileDir).Path
                if ($resolvedProfile.StartsWith($resolvedRound + [IO.Path]::DirectorySeparatorChar,
                        [StringComparison]::OrdinalIgnoreCase)) {
                    Get-ChildItem -LiteralPath $resolvedProfile -File -Recurse -Force |
                        ForEach-Object { [IO.File]::Delete($_.FullName) }
                    Get-ChildItem -LiteralPath $resolvedProfile -Directory -Recurse -Force |
                        Sort-Object { $_.FullName.Length } -Descending |
                        ForEach-Object { [IO.Directory]::Delete($_.FullName, $false) }
                    [IO.Directory]::Delete($resolvedProfile, $false)
                }
            }
        }
        if ($rows.Count -eq 0) { throw "Sin muestras en ronda $round" }
        $rows | Export-Csv -LiteralPath (Join-Path $roundDir 'samples.csv')
        $phases = $rows | Group-Object phase | ForEach-Object {
            $group = @($_.Group)
            if ($group.Count -lt 2) { return }
            $first = $group[0]
            $last = $group[-1]
            $durationMs = $last.elapsedMs - $first.elapsedMs
            $gpuD = @($group | Where-Object { $null -ne $_.gpuDedicatedMiB } |
                ForEach-Object { [double]$_.gpuDedicatedMiB })
            $gpuS = @($group | Where-Object { $null -ne $_.gpuSharedMiB } |
                ForEach-Object { [double]$_.gpuSharedMiB })
            [pscustomobject]@{
                round = $round
                phase = $_.Name
                samples = $group.Count
                privateMiB = [math]::Round(($group | Measure-Object privateMiB -Average).Average, 2)
                peakPrivateMiB = [math]::Round(($group | Measure-Object privateMiB -Maximum).Maximum, 2)
                residentMiB = [math]::Round(($group | Measure-Object residentMiB -Average).Average, 2)
                peakResidentMiB = [math]::Round(($group | Measure-Object residentMiB -Maximum).Maximum, 2)
                gpuDedicatedMiB = if ($gpuD.Count) { [math]::Round(($gpuD | Measure-Object -Average).Average, 2) } else { $null }
                peakGpuDedicatedMiB = if ($gpuD.Count) { [math]::Round(($gpuD | Measure-Object -Maximum).Maximum, 2) } else { $null }
                gpuSharedMiB = if ($gpuS.Count) { [math]::Round(($gpuS | Measure-Object -Average).Average, 2) } else { $null }
                cpuOneCorePct = if ($durationMs -gt 0) {
                    [math]::Round(100 * ($last.cpuMs - $first.cpuMs) / $durationMs, 2)
                } else { $null }
                frames = $last.frames - $first.frames
                fps = if ($durationMs -gt 0) {
                    [math]::Round(1000 * ($last.frames - $first.frames) / $durationMs, 2)
                } else { $null }
                rows = $last.rows
                coversLoaded = ($group | Measure-Object coversLoaded -Maximum).Maximum
                coversFailed = ($group | Measure-Object coversFailed -Maximum).Maximum
                textureCount = ($group | Measure-Object textureCount -Maximum).Maximum
                textureBytes = ($group | Measure-Object textureBytes -Maximum).Maximum
                posStart = $first.positionMs
                posEnd = $last.positionMs
                lyricsLines = $last.lyricsLines
                fullCoverBytes = ($group | Measure-Object fullCoverBytes -Maximum).Maximum
                effectState = $last.effectState
                effectUpdates = ($group | Measure-Object effectUpdates -Maximum).Maximum
                effectRenderUsAvg = $last.effectRenderUsAvg
                effectRenderUsMax = ($group | Measure-Object effectRenderUsMax -Maximum).Maximum
                effectOrbs = ($group | Measure-Object effectOrbs -Maximum).Maximum
                frameP95Us = $last.frameP95Us
                frameMaxUs = $last.frameMaxUs
                frameMeanUs = $last.frameMeanUs
                drawP95Us = $last.drawP95Us
                audioLevelMax = [math]::Round(($group | Measure-Object audioLevel -Maximum).Maximum, 5)
                audioLowMax = [math]::Round(($group | Measure-Object audioLow -Maximum).Maximum, 5)
                audioMidMax = [math]::Round(($group | Measure-Object audioMid -Maximum).Maximum, 5)
                audioHighMax = [math]::Round(($group | Measure-Object audioHigh -Maximum).Maximum, 5)
                audioKickMax = [math]::Round(($group | Measure-Object audioKick -Maximum).Maximum, 5)
                audioTransientMax = [math]::Round(($group | Measure-Object audioTransient -Maximum).Maximum, 5)
                audioCentroidAvg = [math]::Round(($group | Measure-Object audioCentroid -Average).Average, 5)
            }
        }
        $phases | Export-Csv -LiteralPath (Join-Path $roundDir 'phases.csv')
        $finalProbe = Get-Content -LiteralPath $probePath -Raw | ConvertFrom-Json
        if ($ExpectedTracks -gt 0 -and $finalProbe.rows -lt $ExpectedTracks) {
            throw "Se esperaban $ExpectedTracks pistas, se vieron $($finalProbe.rows)"
        }
        if ($ExpectedMinCovers -gt 0 -and $finalProbe.coversLoaded -lt $ExpectedMinCovers) {
            throw "Se esperaban $ExpectedMinCovers portadas, se cargaron $($finalProbe.coversLoaded)"
        }
        $now = @($phases | Where-Object phase -eq 'now-playing')
        $pause = @($phases | Where-Object phase -eq 'paused')
        if (-not $NoAudio -and $now.Count) {
            $advanced = $now[0].posEnd - $now[0].posStart
            if ($advanced -lt 3000) { throw "La reproducción no avanzó lo suficiente: $advanced ms" }
        }
        if ($pause.Count -and $NoAudio -eq $false) {
            $drift = [math]::Abs($pause[0].posEnd - $pause[0].posStart)
            if ($drift -gt 150) { throw "La pausa no retuvo la posición: $drift ms" }
        }
        if ($Effect -ne 'off' -and $now.Count) {
            if ($now[0].effectUpdates -lt 1) {
                throw "El efecto $Effect no registró actualizaciones en «En reproducción»"
            }
            if ($now[0].effectOrbs -lt 1) {
                throw "El efecto $Effect no produjo orbes"
            }
            if (-not $NoAudio -and $now[0].audioLevelMax -lt 0.0008) {
                throw "El efecto $Effect no recibió niveles de audio medibles"
            }
        }
        if ($Effect -eq 'off' -and @($phases | Where-Object { $_.effectUpdates -gt 0 }).Count -gt 0) {
            throw "El modo sin efecto registró actualizaciones del shader"
        }
        if ($ViewsTour) {
            $requiredPhases = @('view-home','view-albums','view-artists','view-search',
                'view-queue','view-equalizer','view-settings','view-studio',
                'views-retained-10','views-retained-60')
            foreach ($required in $requiredPhases) {
                if (-not @($phases | Where-Object phase -eq $required)) {
                    throw "Falta la fase del recorrido de vistas: $required"
                }
            }
            $homePhase = @($phases | Where-Object phase -eq 'view-home')[0]
            $retained10 = @($phases | Where-Object phase -eq 'views-retained-10')[0]
            $retained60 = @($phases | Where-Object phase -eq 'views-retained-60')[0]
            Write-Output ("retention Δ10={0:+0.00;-0.00;0.00} MiB Δ60={1:+0.00;-0.00;0.00} MiB" -f
                ($retained10.privateMiB - $homePhase.privateMiB),
                ($retained60.privateMiB - $homePhase.privateMiB))
        }
        Write-Output "round $round sizeOk=$sizeOk exit=$($process.ExitCode)"
        $phases | Format-Table -AutoSize
    }
} finally {
    $null = [IntegratedWindow]::SetThreadDpiAwarenessContext($oldDpi)
}
