param(
    [Parameter(Mandatory)][string]$Executable,
    [ValidateSet('full','empty','no-bloom','no-art')][string[]]$Variant = @('full'),
    [ValidateRange(1,10)][int]$Rounds = 3,
    [ValidateRange(3000,4200)][int]$HoldMs = 3200,
    [switch]$Capture,
    [string]$FixtureRoot = '',
    [switch]$Routes,
    [ValidateSet('home-settings-home','home-queue-home',
                 'home-settings-library-audio-library','settings-queue-settings',
                 'home-library-home','home-genres-home',
                 'home-eq-home','home-nowplaying-home','home-studio-home')]
    [string[]]$RouteList = @('home-settings-home','home-queue-home',
        'home-settings-library-audio-library','settings-queue-settings',
        'home-library-home','home-genres-home',
        'home-eq-home','home-nowplaying-home','home-studio-home'),
    [ValidateRange(0,20)][int]$Cycles = 0,
    [ValidateRange(50,2000)][int]$ProbeMs = 150,
    [switch]$Gc,
    [switch]$DropLatches,
    [switch]$NoImageCache,
    [switch]$HeapTrim,
    [switch]$NoAudio
)
$ErrorActionPreference = 'Stop'
$exe = (Resolve-Path -LiteralPath $Executable).Path
$repo = Split-Path -Parent $PSScriptRoot
$root = Join-Path $repo ('target/bench-memory-' + [guid]::NewGuid().ToString('N'))
$null = New-Item -ItemType Directory -Path $root
if ($FixtureRoot) { $FixtureRoot = (Resolve-Path -LiteralPath $FixtureRoot).Path }
if (!('PrivateQaDesktop' -as [type])) { Add-Type -Path (Join-Path $repo 'scripts/windows/PrivateQaDesktop.cs') }

function Invoke-FixtureEncoder([string[]]$ArgsList) {
    & ffmpeg -nostdin -hide_banner -loglevel error -filter_threads 1 -threads 1 @ArgsList
    if ($LASTEXITCODE) { throw "FFmpeg failed ($LASTEXITCODE)" }
}

function New-Fixture([bool]$WithArt) {
    $kind = if ($WithArt) { 'art' } else { 'no-art' }
    if ($FixtureRoot) {
        # Reuse means one prepared source for every candidate; only the index is rebuilt.
        $media = Join-Path $FixtureRoot $kind
        $flac = @(Get-ChildItem -LiteralPath $media -Filter '*.flac' -ErrorAction Stop)
        if ($flac.Count -ne 416) { throw "Fixture $media has $($flac.Count) FLAC, expected 416" }
        if ($WithArt) {
            $covers = @(Get-ChildItem -LiteralPath $FixtureRoot -Filter 'cover-*.jpg')
            if ($covers.Count -ne 104) { throw "Fixture $FixtureRoot has $($covers.Count) covers, expected 104" }
        }
        return $media
    }
    $media = Join-Path $root $kind
    $null = New-Item -ItemType Directory -Path $media
    if ($WithArt) {
        Invoke-FixtureEncoder @('-f','lavfi','-i','testsrc2=size=768x768:rate=24',
            '-frames:v','104','-threads','1','-q:v','4',(Join-Path $root 'cover-%03d.jpg'))
    }
    foreach ($seconds in @(12,150)) {
        Invoke-FixtureEncoder @('-f','lavfi','-i','sine=frequency=330:sample_rate=44100',
            '-t',"$seconds",'-ac','2','-c:a','flac',(Join-Path $root "$kind-$seconds.flac"))
    }
    for ($i = 0; $i -lt 416; ++$i) {
        $album = [int][math]::Floor($i / 4) + 1
        $artist = [int][math]::Floor(($album - 1) / 4) + 1
        $seconds = if ($i -eq 0) { 150 } else { 12 }
        $number = '{0:d3}' -f ($i + 1)
        $argsList = @('-i',(Join-Path $root "$kind-$seconds.flac"))
        if ($WithArt) {
            $argsList += @('-i',(Join-Path $root ('cover-{0:d3}.jpg' -f $album)),
                '-map','0:a','-map','1:v','-disposition:v','attached_pic')
        }
        Invoke-FixtureEncoder ($argsList + @('-c','copy','-metadata',"title=Pista $number",
            '-metadata',"artist=Artista $artist",'-metadata',"album=Álbum $album",
            '-metadata',"genre=Género $($artist % 6)",(Join-Path $media "$number.flac")))
        if ($i -eq 0) {
            Set-Content -LiteralPath (Join-Path $media "$number.lrc") -Encoding utf8 `
                -Value '[00:04.00]Inicio del campo','[00:07.00]Segundo verso'
        }
    }
    return $media
}

function Set-Profile([string]$Profile, [string]$Kind) {
    $bloom = if ($Kind -eq 'no-bloom') { 'off' } else { 'intense' }
    $settings = @{ theme='dark'; bloomIntensity=$bloom; liteMode=$false; volume=0; onboardingVersion=1;
        internetEnabled=$false; autoCheckUpdates=$false; enableDiscordRichPresence=$false;
        autoAnalyzeLibrary=$false; floatingPlayerEnabled=$false; downloadLyricsOnline=$false }
    $settings | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $Profile 'v5-settings.json') -Encoding utf8
}

function Get-GpuUsage([int]$ProcessId) {
    try {
        $gpu = @(Get-CimInstance -ClassName Win32_PerfFormattedData_GPUPerformanceCounters_GPUProcessMemory `
            -Filter "Name LIKE 'pid_${ProcessId}_%'" -ErrorAction Stop)
        [pscustomobject]@{
            dedicatedMiB = [math]::Round((($gpu | Measure-Object DedicatedUsage -Sum).Sum) / 1MB, 2)
            sharedMiB = [math]::Round((($gpu | Measure-Object SharedUsage -Sum).Sum) / 1MB, 2)
        }
    } catch {
        [pscustomobject]@{ dedicatedMiB = $null; sharedMiB = $null }
    }
}

function Invoke-SampledRun([string]$Profile, [string]$Run, [string]$Launch, [int]$TimeoutS) {
    $null = New-Item -ItemType Directory -Path $Run
    foreach ($name in @('v5-session.json','shell.ini','.qa-frame-count.json','.qa-startup-timing.log')) {
        $path = Join-Path $Profile $name
        if (Test-Path -LiteralPath $path) { Move-Item -LiteralPath $path -Destination (Join-Path $Run "previous-$name") }
    }
    $desktop = [PrivateQaDesktop]::new()
    $process = $null
    $samples = [Collections.Generic.List[object]]::new()
    $watch = [Diagnostics.Stopwatch]::StartNew()
    try {
        $launchEnv = @{ QT_QPA_PLATFORM='windows'; QSG_RHI_BACKEND='d3d11';
            QT_QUICK_BACKEND=$null; CIACCO_QA_STARTUP_TIMING='1' }
        $savedEnv = @{}
        try {
            foreach ($key in $launchEnv.Keys) {
                $savedEnv[$key] = [Environment]::GetEnvironmentVariable($key)
                [Environment]::SetEnvironmentVariable($key, $launchEnv[$key], 'Process')
            }
            $process = $desktop.Start($exe, $Launch, (Split-Path -Parent $exe))
        } finally {
            foreach ($key in $savedEnv.Keys) { [Environment]::SetEnvironmentVariable($key, $savedEnv[$key], 'Process') }
        }
        $probe = Join-Path $Profile '.qa-frame-count.json'
        $lastTick = -1
        $lastGpu = -1000
        while (!$process.HasExited -and $watch.Elapsed.TotalSeconds -lt $TimeoutS) {
            Start-Sleep -Milliseconds 160
            if (!(Test-Path -LiteralPath $probe)) { continue }
            try { $sample = Get-Content -LiteralPath $probe -Raw | ConvertFrom-Json -AsHashtable }
            catch { continue }
            if (!$sample -or $sample.elapsedMs -eq $lastTick) { continue }
            $lastTick = $sample.elapsedMs
            $process.Refresh()
            if ($process.HasExited) { break }
            $sample.privateMiB = [math]::Round($process.PrivateMemorySize64 / 1MB, 2)
            $sample.residentMiB = [math]::Round($process.WorkingSet64 / 1MB, 2)
            $sample.cpuMs = $process.TotalProcessorTime.TotalMilliseconds
            if ($sample.elapsedMs - $lastGpu -ge 1000) {
                $gpu = Get-GpuUsage $process.Id
                $sample.gpuDedicatedMiB = $gpu.dedicatedMiB
                $sample.gpuSharedMiB = $gpu.sharedMiB
                $lastGpu = $sample.elapsedMs
            }
            $samples.Add($sample)
        }
        if (!$process.HasExited -or $process.ExitCode) { throw "Run did not finish cleanly. Run: $Run" }
    } finally {
        if ($process -and !$process.HasExited) { $process.Kill(); $process.WaitForExit() }
        $desktop.Dispose()
        $samples.ToArray() | ConvertTo-Json -AsArray -Depth 6 | Set-Content (Join-Path $Run 'samples.json')
        $trace = Join-Path $Profile '.qa-startup-timing.log'
        if (Test-Path -LiteralPath $trace) { Copy-Item -LiteralPath $trace -Destination (Join-Path $Run 'startup.log') }
    }
    return ,$samples.ToArray()
}

function Write-Summary($Samples, [string]$Run, [int]$Expected) {
    $valid = @($Samples | Where-Object {
        $_.renderingOnD3D11 -and $_.visible -and $_.tracks -eq $Expected })
    $summary = foreach ($group in ($valid | Group-Object { $_.phase })) {
        $steady = @($group.Group | Select-Object -Skip 1)
        if (!$steady.Count) { continue }
        $first = $steady[0]; $last = $steady[-1]
        $interval = $last.elapsedMs - $first.elapsedMs
        $gpuD = @($steady | ForEach-Object { $_.gpuDedicatedMiB } | Where-Object { $null -ne $_ })
        $gpuS = @($steady | ForEach-Object { $_.gpuSharedMiB } | Where-Object { $null -ne $_ })
        [pscustomobject]@{
            phase=$group.Name; samples=$steady.Count
            privateMiB=[math]::Round(($steady | Measure-Object -Property privateMiB -Average).Average, 2)
            residentMiB=[math]::Round(($steady | Measure-Object -Property residentMiB -Average).Average, 2)
            peakPrivateMiB=($group.Group | Measure-Object -Property privateMiB -Maximum).Maximum
            gpuDedicatedMiB=if ($gpuD.Count) { [math]::Round(($gpuD | Measure-Object -Average).Average, 2) } else { $null }
            gpuSharedMiB=if ($gpuS.Count) { [math]::Round(($gpuS | Measure-Object -Average).Average, 2) } else { $null }
            peakGpuDedicatedMiB=if ($gpuD.Count) { ($gpuD | Measure-Object -Maximum).Maximum } else { $null }
            cpuOneCorePct=if ($interval -gt 0) { [math]::Round(100 * ($last.cpuMs - $first.cpuMs) / $interval, 2) }
            renderFramesPerSecond=if ($interval -gt 0) { [math]::Round(1000 * ($last.frames - $first.frames) / $interval, 2) }
        }
    }
    $summary | Export-Csv -LiteralPath (Join-Path $Run 'phases.csv')
    return ,$valid
}

function Invoke-Tour([string]$Profile, [string]$Run, [int]$Expected, [string]$Import = '') {
    $setup = $Import -ne ''
    $launch = "--app-data `"$Profile`" --no-sync --no-agent-api --smoke --qa-frame-count --qa-probe-ms=$ProbeMs"
    if ($setup) {
        $launch += " --no-audio --import `"$Import`""
    } else {
        $launch += " --smoke-hold=$HoldMs"
        if ($NoAudio) { $launch += " --no-audio" }
        if ($Capture) { $launch += " --capture-dir `"$Run`"" }
    }
    $samples = Invoke-SampledRun $Profile $Run $launch 130
    $valid = Write-Summary $samples $Run $Expected
    if (!$valid.Count) { throw "Expected D3D11 and $Expected tracks. Run: $Run" }
    if (!$setup -and $Expected -gt 0) {
        $phases = @('home','play','library-albums','nowplaying','lyrics-studio','home-playing','home-paused')
        foreach ($phase in $phases) {
            if (@($valid | Where-Object phase -eq $phase).Count -lt 2) { throw "Missing phase $phase in $Run" }
        }
        $playing = @($valid | Where-Object { $_.phase -eq 'home-playing' -and $_.playing })
        $paused = @($valid | Where-Object { $_.phase -eq 'home-paused' -and !$_.playing })
        if ($playing.Count -lt 2 -or ($playing[-1].positionMs - $playing[0].positionMs) -lt 600 -or
            !$paused.Count -or [math]::Abs($paused[-1].positionMs - $paused[0].positionMs) -gt 150) {
            throw "Could not confirm advancing playback and a held pause. Run: $Run"
        }
    }
}

function Invoke-Route([string]$Profile, [string]$Run, [int]$Expected, [string]$Route) {
    $launch = "--app-data `"$Profile`" --no-sync --no-agent-api --smoke --qa-frame-count " +
              "--qa-probe-ms=$ProbeMs --smoke-hold=$HoldMs --smoke-route=$Route"
    if ($Cycles -gt 0) { $launch += " --smoke-cycles=$Cycles" }
    if ($Gc) { $launch += " --smoke-gc" }
    if ($DropLatches) { $launch += " --qa-drop-latches" }
    if ($NoImageCache) { $launch += " --qa-no-image-cache" }
    if ($HeapTrim) { $launch += " --qa-heap-trim" }
    if ($Capture) { $launch += " --capture-dir `"$Run`"" }
    $samples = Invoke-SampledRun $Profile $Run $launch 300
    $valid = Write-Summary $samples $Run $Expected
    if (!$valid.Count) { throw "Expected D3D11 and $Expected tracks. Run: $Run" }
    foreach ($phase in @('route-home','route-retained-10','route-retained-60')) {
        if (@($valid | Where-Object phase -eq $phase).Count -lt 2) { throw "Missing phase $phase in $Run" }
    }
    if ($Gc -and !@($valid | Where-Object phase -eq 'route-gc').Count) { throw "Missing phase route-gc in $Run" }
    if ($Cycles -gt 0) {
        foreach ($phase in @("cycle-1-open", "cycle-$Cycles-open")) {
            if (!@($valid | Where-Object phase -eq $phase).Count) { throw "Missing phase $phase in $Run" }
        }
    } elseif ($Route -eq 'home-settings-library-audio-library') {
        foreach ($phase in @('settings-biblioteca','settings-audio','settings-closed')) {
            if (!@($valid | Where-Object phase -eq $phase).Count) { throw "Missing phase $phase in $Run" }
        }
    } elseif ($Route -eq 'home-library-home') {
        foreach ($phase in @('library-albums','library-artists','library-genres','library-closed')) {
            if (!@($valid | Where-Object phase -eq $phase).Count) { throw "Missing phase $phase in $Run" }
        }
    } elseif (!@($valid | Where-Object phase -eq 'route-open').Count) {
        throw "Missing phase route-open in $Run"
    }
}

Write-Host "Results: $root"
@{ sha256=(Get-FileHash -LiteralPath $exe).Hash; executable=$exe; renderer='D3D11, private desktop';
   captured=$Capture.IsPresent; holdMs=$HoldMs; variants=$Variant; rounds=$Rounds;
   fixtureRoot=$FixtureRoot; routes=$Routes.IsPresent; routeList=$RouteList; cycles=$Cycles;
   probeMs=$ProbeMs; gc=$Gc.IsPresent; dropLatches=$DropLatches.IsPresent; noImageCache=$NoImageCache.IsPresent; heapTrim=$HeapTrim.IsPresent; noAudio=$NoAudio.IsPresent;
   windows=[Environment]::OSVersion.VersionString;
   logicalCpu=[Environment]::ProcessorCount; checkout=(& git -C $repo rev-parse HEAD) } |
    ConvertTo-Json | Set-Content -LiteralPath (Join-Path $root 'run.json')

if ($Routes) {
    $profile = Join-Path $root 'profile-art'
    $null = New-Item -ItemType Directory -Path $profile
    Set-Profile $profile 'full'
    Write-Host 'Indexing fixture art'
    $media = New-Fixture $true
    Invoke-Tour $profile (Join-Path $root 'setup-art') 416 $media
    $covers = @(Get-ChildItem -LiteralPath (Join-Path $profile 'Cache/Covers') -Filter '*.jpg').Count
    if ($covers -ne 104) { throw "Expected 104 extracted covers, found $covers in $profile" }
    for ($round = 1; $round -le $Rounds; ++$round) {
        foreach ($route in $RouteList) {
            Write-Host "Round $round / $route"
            Set-Profile $profile 'full'
            Invoke-Route $profile (Join-Path $root "$round-$route") 416 $route
        }
    }
    return
}

$profiles = @{}
if ($Variant -contains 'empty') { $profiles.empty = Join-Path $root 'profile-empty' }
if ($Variant -contains 'full' -or $Variant -contains 'no-bloom') { $profiles.art = Join-Path $root 'profile-art' }
if ($Variant -contains 'no-art') { $profiles.'no-art' = Join-Path $root 'profile-no-art' }
foreach ($kind in $profiles.Keys) {
    $profile = $profiles[$kind]
    $null = New-Item -ItemType Directory -Path $profile
    Set-Profile $profile 'full'
    if ($kind -eq 'empty') { continue }
    Write-Host "Indexing fixture $kind"
    $media = New-Fixture ($kind -eq 'art')
    Invoke-Tour $profile (Join-Path $root "setup-$kind") 416 $media
    $coverDir = Join-Path $profile 'Cache/Covers'
    $covers = if (Test-Path -LiteralPath $coverDir) { @(Get-ChildItem -LiteralPath $coverDir -Filter '*.jpg').Count } else { 0 }
    $expectedCovers = if ($kind -eq 'art') { 104 } else { 0 }
    if ($covers -ne $expectedCovers) { throw "Expected $expectedCovers extracted covers, found $covers in $profile" }
}
for ($round = 1; $round -le $Rounds; ++$round) {
    foreach ($kind in $Variant) {
        $profileKey = if ($kind -in 'full','no-bloom') { 'art' } else { $kind }
        $profile = $profiles[$profileKey]
        $expected = if ($kind -eq 'empty') { 0 } else { 416 }
        Write-Host "Round $round / $kind"
        Set-Profile $profile $kind
        Invoke-Tour $profile (Join-Path $root "$round-$kind") $expected
    }
}
