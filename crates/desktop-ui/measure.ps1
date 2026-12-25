param(
    [Parameter(Mandatory)][string]$Executable,
    [Parameter(Mandatory)][string]$Profile,
    [string]$OutputDir = (Join-Path $PSScriptRoot 'measure-output'),
    [ValidateRange(960, 3840)][int]$Width = 1280,
    [ValidateRange(620, 2160)][int]$Height = 800,
    [ValidateSet('dark', 'light')][string]$Theme = 'dark',
    [ValidateRange(1, 10)][int]$Rounds = 3,
    [switch]$NoAudio
)
$ErrorActionPreference = 'Stop'
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class CiaccoMeasureNative {
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
    [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
    [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr h, ref POINT p);
    [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr value);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int cx, int cy, uint flags);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int cmd);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint msg, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] public static extern uint MapVirtualKey(uint code, uint mapType);
    [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    public static IntPtr PackPoint(int x, int y) => new IntPtr((y << 16) | (x & 0xffff));
    public static IntPtr PackWheel(int delta) => new IntPtr(unchecked((int)((uint)(delta & 0xffff) << 16)));
}
'@

$oldDpi = [CiaccoMeasureNative]::SetThreadDpiAwarenessContext([intptr](-4))
$exe = (Resolve-Path -LiteralPath $Executable).Path
$template = (Resolve-Path -LiteralPath $Profile).Path
$output = [IO.Path]::GetFullPath($OutputDir)
$null = New-Item -ItemType Directory -Path $output -Force
$tempBase = [IO.Path]::GetFullPath($env:TEMP).TrimEnd('\') + '\'
$allSamples = [Collections.Generic.List[object]]::new()
$roundSummaries = [Collections.Generic.List[object]]::new()
$process = $null
$workProfile = $null
$roundDir = $null

function Wait-Window([System.Diagnostics.Process]$proc, [int]$seconds) {
    $limit = (Get-Date).AddSeconds($seconds)
    while ((Get-Date) -lt $limit -and -not $proc.HasExited) {
        try { $proc.Refresh() } catch { break }
        $candidate = $proc.MainWindowHandle
        if ($candidate -ne [intptr]::Zero) {
            $rect = [CiaccoMeasureNative+RECT]::new()
            if ([CiaccoMeasureNative]::GetClientRect($candidate, [ref]$rect) -and
                $rect.Right -gt 100 -and $rect.Bottom -gt 100) {
                return $candidate
            }
        }
        Start-Sleep -Milliseconds 100
    }
    return [intptr]::Zero
}

function Ensure-Visible([IntPtr]$hwnd) {
    if ([CiaccoMeasureNative]::GetForegroundWindow() -ne $hwnd) {
        $null = [CiaccoMeasureNative]::SetForegroundWindow($hwnd)
        Start-Sleep -Milliseconds 120
    }
    $null = [CiaccoMeasureNative]::SetWindowPos($hwnd, [intptr](-1), 0, 0, 0, 0, 0x13)
}

function Send-Click([IntPtr]$hwnd, [int]$x, [int]$y) {
    Ensure-Visible $hwnd
    $scale = [CiaccoMeasureNative]::GetDpiForWindow($hwnd) / 96.0
    $point = [CiaccoMeasureNative]::PackPoint(
        [int][Math]::Round($x * $scale),
        [int][Math]::Round($y * $scale)
    )
    $null = [CiaccoMeasureNative]::PostMessage($hwnd, 0x0200, [intptr]0, $point)
    $null = [CiaccoMeasureNative]::PostMessage($hwnd, 0x0201, [intptr]1, $point)
    Start-Sleep -Milliseconds 50
    $null = [CiaccoMeasureNative]::PostMessage($hwnd, 0x0202, [intptr]0, $point)
    Start-Sleep -Milliseconds 300
}

function Send-Hover([IntPtr]$hwnd, [int]$x, [int]$y) {
    Ensure-Visible $hwnd
    $scale = [CiaccoMeasureNative]::GetDpiForWindow($hwnd) / 96.0
    $point = [CiaccoMeasureNative]::PackPoint(
        [int][Math]::Round($x * $scale),
        [int][Math]::Round($y * $scale)
    )
    $null = [CiaccoMeasureNative]::PostMessage($hwnd, 0x0200, [intptr]0, $point)
    # Now Playing hides its transport in the resting state; hover starts the
    # 210 ms reveal before the click arrives.
    Start-Sleep -Milliseconds 380
}

function Send-Escape([IntPtr]$hwnd) {
    Ensure-Visible $hwnd
    $scan = [int][CiaccoMeasureNative]::MapVirtualKey(0x1B, 0)
    $down = [intptr](1 -bor (($scan -band 0xff) -shl 16))
    $up = [intptr]([int64]$down -bor 0xc0000000)
    $null = [CiaccoMeasureNative]::PostMessage($hwnd, 0x0100, [intptr]0x1B, $down)
    Start-Sleep -Milliseconds 40
    $null = [CiaccoMeasureNative]::PostMessage($hwnd, 0x0101, [intptr]0x1B, $up)
    Start-Sleep -Milliseconds 300
}

function Send-Space([IntPtr]$hwnd) {
    Ensure-Visible $hwnd
    $scan = [int][CiaccoMeasureNative]::MapVirtualKey(0x20, 0)
    $down = [intptr](1 -bor (($scan -band 0xff) -shl 16))
    $up = [intptr]([int64]$down -bor 0xc0000000)
    $null = [CiaccoMeasureNative]::PostMessage($hwnd, 0x0100, [intptr]0x20, $down)
    Start-Sleep -Milliseconds 40
    $null = [CiaccoMeasureNative]::PostMessage($hwnd, 0x0101, [intptr]0x20, $up)
    Start-Sleep -Milliseconds 300
}

function Send-Wheel([IntPtr]$hwnd, [int]$x, [int]$y, [int]$notches) {
    $scale = [CiaccoMeasureNative]::GetDpiForWindow($hwnd) / 96.0
    $point = [CiaccoMeasureNative+POINT]::new()
    $point.X = [int][Math]::Round($x * $scale)
    $point.Y = [int][Math]::Round($y * $scale)
    $null = [CiaccoMeasureNative]::ClientToScreen($hwnd, [ref]$point)
    $lp = [CiaccoMeasureNative]::PackPoint($point.X, $point.Y)
    $null = [CiaccoMeasureNative]::PostMessage($hwnd, 0x020A, [CiaccoMeasureNative]::PackWheel(-120 * $notches), $lp)
}

function Set-MeasureSettings([string]$profile, [string]$theme) {
    $path = Join-Path $profile 'v5-settings.json'
    $settings = Get-Content -LiteralPath $path -Raw | ConvertFrom-Json
    $settings | Add-Member -NotePropertyName theme -NotePropertyValue $theme -Force
    $settings | Add-Member -NotePropertyName volume -NotePropertyValue 0 -Force
    $settings | Add-Member -NotePropertyName liteMode -NotePropertyValue $false -Force
    $settings | Add-Member -NotePropertyName reducedMotion -NotePropertyValue $false -Force
    $settings | Add-Member -NotePropertyName bloomIntensity -NotePropertyValue 'intense' -Force
    $settings | ConvertTo-Json -Depth 20 | Set-Content -LiteralPath $path -Encoding utf8
}

function Add-EightLineLyrics([string]$profile) {
    $sqlite = Get-Command sqlite3 -ErrorAction SilentlyContinue
    if (-not $sqlite) {
        Write-Warning 'sqlite3 no disponible: la medición usará la letra existente del perfil.'
        return
    }
    $db = Join-Path $profile 'ciacco-v5.db'
    if (-not (Test-Path -LiteralPath $db)) { return }
    $trackPath = (& $sqlite.Source $db "select Path from Track where TrackID=1 limit 1;" | Select-Object -First 1)
    if (-not $trackPath -or -not (Test-Path -LiteralPath $trackPath)) { return }
    $media = Join-Path $profile 'measure-media'
    $null = New-Item -ItemType Directory -Path $media -Force
    $flac = Join-Path $media '001.flac'
    Copy-Item -LiteralPath $trackPath -Destination $flac -Force
    Set-Content -LiteralPath (Join-Path $media '001.lrc') -Encoding utf8 -Value @(
        '[00:00.50]Verso uno en la ventana',
        '[00:02.00]Verso dos entre la niebla',
        '[00:03.50]Verso tres sobre la calle',
        '[00:05.00]Verso cuatro sin apuro',
        '[00:06.50]Verso cinco en el aire',
        '[00:08.00]Verso seis de madrugada, la ciudad respira lento y nos encuentra en otra parte',
        '[00:09.50]Verso siete que se aleja',
        '[00:11.00]Verso ocho al despertar'
    )
    $newPath = $flac.Replace("'", "''")
    $safePath = $newPath.ToLowerInvariant()
    & $sqlite.Source $db "update Track set Path='$newPath', SafePath='$safePath' where TrackID=1;"
}

function Get-GpuUsage([int]$processId) {
    try {
        $gpu = @(Get-CimInstance `
            -ClassName Win32_PerfFormattedData_GPUPerformanceCounters_GPUProcessMemory `
            -Filter "Name LIKE 'pid_${processId}_%'" -ErrorAction Stop)
        if ($gpu.Count -eq 0) { return $null }
        [pscustomobject]@{
            dedicatedMiB = [math]::Round(($gpu | Measure-Object DedicatedUsage -Sum).Sum / 1MB, 2)
            sharedMiB = [math]::Round(($gpu | Measure-Object SharedUsage -Sum).Sum / 1MB, 2)
        }
    } catch {
        $null
    }
}

function Invoke-Phase(
    [System.Diagnostics.Process]$proc,
    [IntPtr]$hwnd,
    [string]$phase,
    [int]$durationMs,
    [scriptblock]$onTick = $null,
    [switch]$KeepMinimized
) {
    if (-not $KeepMinimized) { Ensure-Visible $hwnd }
    $samples = [Collections.Generic.List[object]]::new()
    $watch = [Diagnostics.Stopwatch]::StartNew()
    $lastGpu = -10000
    $proc.Refresh()
    $firstCpu = $proc.TotalProcessorTime.TotalMilliseconds
    $lastCpu = $firstCpu
    while ($watch.ElapsedMilliseconds -lt $durationMs) {
        if ($null -ne $onTick) { & $onTick }
        Start-Sleep -Milliseconds 140
        $proc.Refresh()
        if ($proc.HasExited) { throw "El proceso terminó durante la fase $phase." }
        $elapsed = [int]$watch.ElapsedMilliseconds
        $lastCpu = $proc.TotalProcessorTime.TotalMilliseconds
        $gpuD = $null
        $gpuS = $null
        if ($elapsed - $lastGpu -ge 750) {
            $gpu = Get-GpuUsage $proc.Id
            if ($null -ne $gpu) {
                $gpuD = $gpu.dedicatedMiB
                $gpuS = $gpu.sharedMiB
            }
            $lastGpu = $elapsed
        }
        $samples.Add([pscustomobject]@{
            phase = $phase
            elapsedMs = $elapsed
            privateMiB = [math]::Round($proc.PrivateMemorySize64 / 1MB, 2)
            residentMiB = [math]::Round($proc.WorkingSet64 / 1MB, 2)
            cpuMs = [math]::Round($lastCpu, 2)
            gpuDedicatedMiB = $gpuD
            gpuSharedMiB = $gpuS
        }) | Out-Null
    }
    foreach ($sample in $samples) { $allSamples.Add($sample) }
    $elapsed = [double]$watch.ElapsedMilliseconds
    $gpuDedicated = @($samples | ForEach-Object gpuDedicatedMiB | Where-Object { $null -ne $_ })
    $gpuShared = @($samples | ForEach-Object gpuSharedMiB | Where-Object { $null -ne $_ })
    $cpuOneCore = if ($elapsed -gt 0) { [math]::Round(100 * ($lastCpu - $firstCpu) / $elapsed, 2) } else { 0.0 }
    [pscustomobject]@{
        phase = $phase
        samples = $samples.Count
        durationMs = [int]$elapsed
        averagePrivateMiB = if ($samples.Count) { [math]::Round(($samples | Measure-Object privateMiB -Average).Average, 2) } else { $null }
        peakPrivateMiB = if ($samples.Count) { ($samples | Measure-Object privateMiB -Maximum).Maximum } else { $null }
        averageResidentMiB = if ($samples.Count) { [math]::Round(($samples | Measure-Object residentMiB -Average).Average, 2) } else { $null }
        peakResidentMiB = if ($samples.Count) { ($samples | Measure-Object residentMiB -Maximum).Maximum } else { $null }
        averageGpuDedicatedMiB = if ($gpuDedicated.Count) { [math]::Round(($gpuDedicated | Measure-Object -Average).Average, 2) } else { $null }
        peakGpuDedicatedMiB = if ($gpuDedicated.Count) { ($gpuDedicated | Measure-Object -Maximum).Maximum } else { $null }
        averageGpuSharedMiB = if ($gpuShared.Count) { [math]::Round(($gpuShared | Measure-Object -Average).Average, 2) } else { $null }
        cpuOneCorePct = $cpuOneCore
        cpuTotalPct = [math]::Round($cpuOneCore / [math]::Max(1, [Environment]::ProcessorCount), 2)
    }
}

function Get-Median($values) {
    $list = @($values | Where-Object { $null -ne $_ } | ForEach-Object { [double]$_ })
    if ($list.Count -eq 0) { return $null }
    $sorted = @($list | Sort-Object)
    $middle = [int][math]::Floor($sorted.Count / 2)
    if ($sorted.Count % 2 -eq 1) { return $sorted[$middle] }
    return [math]::Round(($sorted[$middle - 1] + $sorted[$middle]) / 2.0, 2)
}

function Remove-WorkProfile([string]$Path) {
    if (-not $Path) { return }
    $resolved = [IO.Path]::GetFullPath($Path)
    if (-not $resolved.StartsWith($tempBase, [StringComparison]::OrdinalIgnoreCase) -or
        (Split-Path $resolved -Leaf) -notlike 'ciacco-ui-measure-*') { return }
    if (-not (Test-Path -LiteralPath $resolved)) { return }
    Start-Sleep -Milliseconds 250
    for ($attempt = 0; $attempt -lt 6; $attempt++) {
        try {
            Get-ChildItem -LiteralPath $resolved -File -Recurse -Force |
                ForEach-Object { [IO.File]::Delete($_.FullName) }
            Get-ChildItem -LiteralPath $resolved -Directory -Recurse -Force |
                Sort-Object { $_.FullName.Length } -Descending |
                ForEach-Object { [IO.Directory]::Delete($_.FullName, $false) }
            [IO.Directory]::Delete($resolved, $false)
            return
        } catch {
            if ($attempt -eq 5) { throw }
            Start-Sleep -Milliseconds 200
        }
    }
}

try {
    # Warm WMI once so the first measured phase is not dominated by module startup.
    $null = Get-GpuUsage (-1)
    for ($round = 1; $round -le $Rounds; $round++) {
        $roundDir = Join-Path $output ("round-{0:d2}" -f $round)
        $null = New-Item -ItemType Directory -Path $roundDir -Force
        $workProfile = Join-Path $tempBase ("ciacco-ui-measure-" + [guid]::NewGuid().ToString('N').Substring(0, 10))
        Copy-Item -LiteralPath $template -Destination $workProfile -Recurse
        foreach ($name in @('agent.json', 'v5-session.json', '.ciacco-profile.lock', '.ciacco-desktop-v5.lock')) {
            $stale = Join-Path $workProfile $name
            if (Test-Path -LiteralPath $stale) { [IO.File]::Delete($stale) }
        }
        Set-MeasureSettings $workProfile $Theme
        Add-EightLineLyrics $workProfile

        $stdout = Join-Path $roundDir 'stdout.log'
        $stderr = Join-Path $roundDir 'stderr.log'
        $launch = @(
            '--profile', ('"' + $workProfile + '"'),
            '--width', "$Width", '--height', "$Height",
            '--smoke-ms', '120000'
        )
        if ($NoAudio) { $launch += '--no-audio' }
        $process = Start-Process -FilePath $exe -ArgumentList $launch -PassThru `
            -WindowStyle Hidden -RedirectStandardOutput $stdout -RedirectStandardError $stderr
        $hwnd = Wait-Window $process 45
        if ($hwnd -eq [intptr]::Zero) {
            throw "No apareció la ventana en la ronda $round. $(Get-Content -LiteralPath $stderr -Raw -ErrorAction SilentlyContinue)"
        }

        $compact = $Width -le 1000
        $sideX = if ($compact) { 32 } else { 100 }
        $homeY = if ($compact) { 134 } else { 163 }
        $songsY = if ($compact) { 269 } else { 319 }
        $trackX = if ($compact) { 320 } else { 520 }
        $sidebarWidth = if ($compact) { 64 } else { 216 }
        $scrollX = $sidebarWidth + [math]::Max(120, ($Width - $sidebarWidth) * 0.45)
        $scrollY = [math]::Max(260, $Height * 0.45)
        $gutter = [math]::Max(28.0, [math]::Min(72.0, $Width * 0.04))
        $columnGap = [math]::Max(32.0, $gutter)
        $columnInset = [math]::Max(20.0, [math]::Min(40.0, $Width * 0.025))
        $bodyWidth = $Width - 2 * $gutter
        $heroWidth = ($bodyWidth - $columnGap) / 2.1
        $paneX = $gutter + $heroWidth + $columnGap + $columnInset + 1.0
        $tabsX = $paneX + 13.0
        $letraX = [int][math]::Round($tabsX + 29.0)
        $colaX = [int][math]::Round($tabsX + 58.0 + 2.0 + 26.0)
        $bodyHeight = $Height - 28.0 - 50.0
        $coverSize = [math]::Max(128.0, [math]::Floor([math]::Min(
            [math]::Min(492.0, $heroWidth - 28.0),
            [math]::Min($bodyHeight - 304.0, $Height * 0.47)
        )))
        $innerWidth = [math]::Min([math]::Max($coverSize, 288.0), $heroWidth)
        $innerX = $gutter + ($heroWidth - $innerWidth) / 2.0
        $coverY = 50.0 + [math]::Max(8.0, $bodyHeight - ($coverSize + 255.0)) * 0.5
        $metaY = $coverY + $coverSize + 26.0
        $controlsY = $metaY + 94.0
        $playX = [int][math]::Round($innerX + $innerWidth * 0.5)
        $playY = [int][math]::Round($controlsY + 28.0)
        $dockCoverX = if ($compact) { 42 } else { 44 }
        $dockCoverY = $Height - 44

        Ensure-Visible $hwnd
        $phases = [Collections.Generic.List[object]]::new()
        $phases.Add((Invoke-Phase $process $hwnd 'startup' 1800))
        Start-Sleep -Milliseconds 600
        $phases.Add((Invoke-Phase $process $hwnd 'home-idle' 2400))

        Send-Click $hwnd $sideX $songsY
        Start-Sleep -Milliseconds 500
        $phases.Add((Invoke-Phase $process $hwnd 'songs-idle' 1800))

        $scrollState = @{ sent = 0 }
        $scrollTick = {
            if ($scrollState.sent -lt 160) {
                Send-Wheel $hwnd $scrollX $scrollY 8
                $scrollState.sent += 8
            }
        }
        $phases.Add((Invoke-Phase $process $hwnd 'songs-scroll' 2300 $scrollTick))

        Send-Click $hwnd $sideX $songsY
        Start-Sleep -Milliseconds 350
        Send-Click $hwnd $trackX 208
        Start-Sleep -Milliseconds 1500
        Send-Click $hwnd $sideX $homeY
        Start-Sleep -Milliseconds 1000
        $phases.Add((Invoke-Phase $process $hwnd 'home-playing' 2900))

        Send-Click $hwnd $dockCoverX $dockCoverY
        Start-Sleep -Milliseconds 900
        $phases.Add((Invoke-Phase $process $hwnd 'now-playing' 3200))

        Send-Click $hwnd $colaX 67
        Start-Sleep -Milliseconds 600
        $phases.Add((Invoke-Phase $process $hwnd 'now-playing-queue' 2300))

        Send-Click $hwnd $letraX 67
        # Space pauses/resumes globally even when the immersive transport is
        # hidden in the resting state; a click on play would race that reveal.
        Send-Space $hwnd
        Start-Sleep -Milliseconds 650
        $phases.Add((Invoke-Phase $process $hwnd 'now-playing-paused' 2300))

        Send-Escape $hwnd
        Start-Sleep -Milliseconds 700
        $phases.Add((Invoke-Phase $process $hwnd 'home-paused' 2300))

        Send-Space $hwnd
        Start-Sleep -Milliseconds 500
        $null = [CiaccoMeasureNative]::ShowWindow($hwnd, 6)
        Start-Sleep -Milliseconds 500
        $phases.Add((Invoke-Phase $process $hwnd 'minimized-home-playing' 2300 -KeepMinimized))
        $null = [CiaccoMeasureNative]::ShowWindow($hwnd, 9)
        Start-Sleep -Milliseconds 500

        $null = [CiaccoMeasureNative]::PostMessage($hwnd, 0x0010, [intptr]0, [intptr]0)
        if (-not $process.WaitForExit(5000)) {
            Stop-Process -Id $process.Id -Force
            throw "La aplicación no cerró al terminar la ronda $round."
        }
        if ($process.ExitCode -ne 0) { throw "Salida $($process.ExitCode) en la ronda $round." }

        $roundPeakPrivate = ($phases | Measure-Object peakPrivateMiB -Maximum).Maximum
        $roundPeakResident = ($phases | Measure-Object peakResidentMiB -Maximum).Maximum
        $roundPeakGpu = ($phases | Measure-Object peakGpuDedicatedMiB -Maximum).Maximum
        $summary = [pscustomobject]@{
            round = $round
            phases = $phases.ToArray()
            peakPrivateMiB = $roundPeakPrivate
            peakResidentMiB = $roundPeakResident
            peakGpuDedicatedMiB = $roundPeakGpu
        }
        $roundSummaries.Add($summary)
        $summary | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath (Join-Path $roundDir 'summary.json') -Encoding utf8
        Write-Output ("round {0}: home-idle {1} MiB, now-playing {2} MiB, peak {3} MiB" -f
            $round,
            ($phases | Where-Object phase -eq 'home-idle').averagePrivateMiB,
            ($phases | Where-Object phase -eq 'now-playing').averagePrivateMiB,
            $roundPeakPrivate)
        Remove-WorkProfile $workProfile
        $workProfile = $null
    }

    $phaseNames = @($roundSummaries[0].phases | ForEach-Object phase)
    $medians = foreach ($name in $phaseNames) {
        $rows = @($roundSummaries | ForEach-Object { $_.phases | Where-Object phase -eq $name })
        $privateAvg = @($rows | ForEach-Object averagePrivateMiB)
        $residentAvg = @($rows | ForEach-Object averageResidentMiB)
        $gpuAvg = @($rows | ForEach-Object averageGpuDedicatedMiB | Where-Object { $null -ne $_ })
        $cpuAvg = @($rows | ForEach-Object cpuOneCorePct)
        $cpuTotalAvg = @($rows | ForEach-Object cpuTotalPct)
        [pscustomobject]@{
            phase = $name
            averagePrivateMiB = Get-Median $privateAvg
            privateRangeMiB = @(($privateAvg | Measure-Object -Minimum -Maximum).Minimum, ($privateAvg | Measure-Object -Maximum).Maximum)
            averageResidentMiB = Get-Median $residentAvg
            averageGpuDedicatedMiB = if ($gpuAvg.Count) { Get-Median $gpuAvg } else { $null }
            cpuOneCorePct = Get-Median $cpuAvg
            cpuTotalPct = Get-Median $cpuTotalAvg
        }
    }
    $allPrivate = @($allSamples | ForEach-Object privateMiB)
    $allResident = @($allSamples | ForEach-Object residentMiB)
    $allGpu = @($allSamples | ForEach-Object gpuDedicatedMiB | Where-Object { $null -ne $_ })
    $allGpuShared = @($allSamples | ForEach-Object gpuSharedMiB | Where-Object { $null -ne $_ })
    $file = Get-Item -LiteralPath $exe
    $result = [pscustomobject]@{
        executable = $exe
        executableBytes = $file.Length
        executableSha256 = (Get-FileHash -Algorithm SHA256 -LiteralPath $exe).Hash
        profileTemplate = $template
        width = $Width
        height = $Height
        theme = $Theme
        audio = -not $NoAudio
        rounds = $Rounds
        operatingSystem = [Environment]::OSVersion.VersionString
        logicalCpu = [Environment]::ProcessorCount
        overallPeaks = [pscustomobject]@{
            privateMiB = ($allPrivate | Measure-Object -Maximum).Maximum
            residentMiB = ($allResident | Measure-Object -Maximum).Maximum
            gpuDedicatedMiB = if ($allGpu.Count) { ($allGpu | Measure-Object -Maximum).Maximum } else { $null }
            gpuSharedMiB = if ($allGpuShared.Count) { ($allGpuShared | Measure-Object -Maximum).Maximum } else { $null }
        }
        median = $medians
        roundSummaries = $roundSummaries.ToArray()
    }
    $result | ConvertTo-Json -Depth 10 | Set-Content -LiteralPath (Join-Path $output 'summary.json') -Encoding utf8
    $medians | Format-Table phase, averagePrivateMiB, privateRangeMiB, averageResidentMiB, averageGpuDedicatedMiB, cpuOneCorePct, cpuTotalPct -AutoSize
} finally {
    if ($null -ne $process -and -not $process.HasExited) {
        Stop-Process -Id $process.Id -Force -ErrorAction SilentlyContinue
        $null = $process.WaitForExit(3000)
    }
    if ($workProfile) { Remove-WorkProfile $workProfile }
    $null = [CiaccoMeasureNative]::SetThreadDpiAwarenessContext($oldDpi)
}
