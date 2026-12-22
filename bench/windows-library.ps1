param(
    [Parameter(Mandatory)][string]$Executable,
    [Parameter(Mandatory)][string]$FixtureRoot,
    [ValidateRange(1,10)][int]$Rounds=3,
    [switch]$ProfileScroll,
    [switch]$WithoutRenderTrace
)
# Foreground QA only: a fresh offline profile per process and targeted window messages.
# Run in Windows PowerShell 7 with Qt/MinGW on PATH. Never send global mouse input.
$ErrorActionPreference='Stop'
$repo=Split-Path -Parent $PSScriptRoot
$exe=(Resolve-Path -LiteralPath $Executable).Path
$fixture=(Resolve-Path -LiteralPath $FixtureRoot).Path
$media=Join-Path $fixture 'art'
if (@(Get-ChildItem -LiteralPath $media -Filter '*.flac').Count -ne 416 -or
    @(Get-ChildItem -LiteralPath $fixture -Filter 'cover-*.jpg').Count -ne 104) {
    throw 'Use the synthetic 416-track / 104-cover fixture created by windows-memory.ps1.'
}
foreach($i in 1..416) {
    if(!(Test-Path -LiteralPath (Join-Path $media ('{0:d3}.flac' -f $i)) -PathType Leaf)){throw 'Unexpected fixture naming'}
}
$root=Join-Path $repo ('target/bench-library-'+[guid]::NewGuid().ToString('N'))
$null=New-Item -ItemType Directory -Path $root
Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes
if(!('CiaccoQaWheel' -as [type])) {
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class CiaccoQaWheel {
 [DllImport("user32.dll",SetLastError=true)]
 public static extern bool PostMessage(IntPtr hwnd, uint message, IntPtr wp, IntPtr lp);
 [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hwnd, IntPtr pid);
 [DllImport("kernel32.dll")] static extern IntPtr OpenThread(uint access, bool inherit, uint id);
 [DllImport("kernel32.dll")] static extern int GetThreadDescription(IntPtr thread, out IntPtr name);
 [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr h);
 [DllImport("kernel32.dll")] static extern IntPtr LocalFree(IntPtr address);
 [DllImport("kernel32.dll")] public static extern bool GetSystemTimes(out long idle, out long kernel, out long user);
 public static bool IsRenderThread(uint id) {
     IntPtr h = OpenThread(0x0800, false, id); // THREAD_QUERY_LIMITED_INFORMATION
     if (h == IntPtr.Zero) return false;
     IntPtr name = IntPtr.Zero;
     try { return GetThreadDescription(h, out name) >= 0 && name != IntPtr.Zero &&
                  Marshal.PtrToStringUni(name) == "QSGRenderThread"; }
     finally { if (name != IntPtr.Zero) LocalFree(name); CloseHandle(h); }
 }
}
"@
}
function Elements($window) {
    $window.FindAll([System.Windows.Automation.TreeScope]::Descendants,
                    [System.Windows.Automation.Condition]::TrueCondition)
}
function Detect($window,[string]$suffix,[int]$wait=7000) {
    $timer=[Diagnostics.Stopwatch]::StartNew()
    do {
        foreach($e in (Elements $window)) {
            if ($e.Current.AutomationId.EndsWith('.'+$suffix) -and !$e.Current.IsOffscreen) { return $e }
        }
        Start-Sleep -Milliseconds 15
    } while($timer.ElapsedMilliseconds -lt $wait)
    throw "Visible control missing: $suffix"
}
function Navigation($window,[string]$rail,[string]$target) {
    $button=Detect $window $rail
    $sw=[Diagnostics.Stopwatch]::StartNew()
    $button.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
    $null=Detect $window $target
    return $sw.Elapsed.TotalMilliseconds
}
function FirstRow($window) {
    $rect=$window.Current.BoundingRectangle
    $top=$rect.Y+$rect.Height*.245; $bottom=$rect.Y+$rect.Height*.835
    $indices=foreach($e in (Elements $window)) {
        if ($e.Current.AutomationId -match '\.libraryTrack-(\d+)$' -and !$e.Current.IsOffscreen -and
            $e.Current.BoundingRectangle.Bottom -gt $top -and $e.Current.BoundingRectangle.Top -lt $bottom) {
            [int]$Matches[1]
        }
    }
    return ($indices|Measure-Object -Minimum).Minimum
}
function Snap($p,$clock) {
    $p.Refresh()
    @{ms=$clock.Elapsed.TotalMilliseconds;cpu=$p.TotalProcessorTime.TotalMilliseconds;
      privateMiB=$p.PrivateMemorySize64/1MB;residentMiB=$p.WorkingSet64/1MB}
}
function ReadProbe($path) {
    try { Get-Content -LiteralPath $path -Raw -ErrorAction Stop | ConvertFrom-Json -AsHashtable }
    catch { $null }
}
function ThreadTimes($p) {
    $p.Refresh()
    $times=@{}
    foreach($thread in $p.Threads){
        try {$times[$thread.Id]=$thread.TotalProcessorTime.TotalMilliseconds}
        catch [System.InvalidOperationException] {} # Thread exited during enumeration.
        catch [System.ComponentModel.Win32Exception] {} # Per-thread snapshot unavailable.
    }
    return $times
}
function SystemTimes {
    [long]$idle=0; [long]$kernel=0; [long]$user=0
    if(![CiaccoQaWheel]::GetSystemTimes([ref]$idle,[ref]$kernel,[ref]$user)){throw 'System CPU accounting unavailable'}
    return @{idle=$idle;total=$kernel+$user}
}
function Measure-Scroll($p,$window,$clock,$coords,$probeFile) {
    $initial=FirstRow $window
    if($ProfileScroll){
        $guiTid=[int][CiaccoQaWheel]::GetWindowThreadProcessId($p.MainWindowHandle,[intptr]::Zero)
        $beforeThreads=ThreadTimes $p
        $beforeSystem=SystemTimes
    }
    $startLocal=[datetime]::Now
    $points=@(Snap $p $clock)
    # Target this exact HWND; no cursor movement, no SendInput, no change to system focus/volume.
    for($i=0;$i -lt 90;++$i) {
        if(![CiaccoQaWheel]::PostMessage($p.MainWindowHandle,0x20A,[intptr](-120 -shl 16),[intptr]$coords)) {
            throw 'Targeted wheel event failed'
        }
        Start-Sleep -Milliseconds 32
        if($i%4 -eq 3){$points+=Snap $p $clock}
        if($i%16 -eq 0){
            $state=ReadProbe $probeFile
            if(!$state -or !$state.active -or !$state.exposed -or !$state.renderingOnD3D11){
                throw 'The sampled QA window was not active and visible throughout scroll'
            }
        }
    }
    $points+=Snap $p $clock
    $endLocal=[datetime]::Now
    if($ProfileScroll){
        $afterSystem=SystemTimes
        $afterThreads=ThreadTimes $p
    }
    Start-Sleep -Milliseconds 350
    $final=FirstRow $window
    if ($null -eq $initial -or $null -eq $final -or $final -le $initial+15) {
        throw "Scroll not demonstrated: first rows $initial -> $final"
    }
    $begin=$points[0];$end=$points[-1]
    $s=@{firstRow=$initial;lastRow=$final;startLocal=$startLocal.ToString("HH:mm:ss.fff");endLocal=$endLocal.ToString("HH:mm:ss.fff");startMs=$begin.ms;endMs=$end.ms;
      cpuOneCorePct=100*($end.cpu-$begin.cpu)/($end.ms-$begin.ms);
      privateMiB=($points.privateMiB|Measure-Object -Average).Average;
      residentMiB=($points.residentMiB|Measure-Object -Average).Average;
      peakPrivateMiB=($points.privateMiB|Measure-Object -Maximum).Maximum}
    if($ProfileScroll){
        # Only common threads; do not invent start/end timestamps for thread churn.
        # Resolve names *after* the measured interval and persist aggregate CPU only.
        $guiMs=0.0; $renderMs=0.0; $otherMs=0.0; $renderThreads=0
        foreach($tid in $beforeThreads.Keys){
            if(!$afterThreads.ContainsKey($tid)){continue}
            $delta=$afterThreads[$tid]-$beforeThreads[$tid]
            if($tid -eq $guiTid){$guiMs+=$delta}
            elseif([CiaccoQaWheel]::IsRenderThread($tid)){$renderMs+=$delta;$renderThreads++}
            else{$otherMs+=$delta}
        }
        $sysTicks=$afterSystem.total-$beforeSystem.total
        $s.profile=@{guiCpuMs=$guiMs;namedRenderCpuMs=$renderMs;otherCpuMs=$otherMs;
            namedRenderThreads=$renderThreads;processCpuMs=$end.cpu-$begin.cpu;
            hostBusyPct=100*(1-($afterSystem.idle-$beforeSystem.idle)/$sysTicks)}
    }
    return $s
}
function RenderStats($profile,$scroll) {
    $a=[TimeSpan]::ParseExact($scroll.startLocal,'hh\:mm\:ss\.fff',$null).TotalMilliseconds
    $b=[TimeSpan]::ParseExact($scroll.endLocal,'hh\:mm\:ss\.fff',$null).TotalMilliseconds
    if($b -lt $a){$b+=86400000}
    $streams=@{}
    foreach($line in [IO.File]::ReadLines((Join-Path $profile 'qt.log'))) {
        if($line -match '^(\d\d:\d\d:\d\d\.\d{3}) qt\.scenegraph\.time\.renderloop: \[window ([^\]]+)\].*syncAndRender: frame rendered in (\d+)ms') {
            $t=[TimeSpan]::ParseExact($Matches[1],'hh\:mm\:ss\.fff',$null).TotalMilliseconds
            if($t -lt $a -and $b -ge 86400000){$t+=86400000}
            if($t -lt $a -or $t -gt $b){continue}
            $id=$Matches[2]
            if(!$streams.ContainsKey($id)){$streams[$id]=[Collections.Generic.List[double]]::new()}
            $streams[$id].Add($t)
        }
    }
    if($streams.Count -ne 1){throw "Expected one active Qt window inside scroll, got $($streams.Count)"}
    $times=@($streams.Values)[0]; if($times.Count -lt 20){throw 'Insufficient render samples'}
    $sorted=@(for($i=1;$i -lt $times.Count;$i++){ $times[$i]-$times[$i-1] }) | Sort-Object
    $duration=$times[-1]-$times[0]
    if($duration -le 0){throw 'Invalid Qt timestamps'}
    [ordered]@{frames=$times.Count;fps=($times.Count-1)*1000/$duration;
      intervalP50Ms=$sorted[[int][Math]::Ceiling(.50*$sorted.Count)-1];
      intervalP95Ms=$sorted[[int][Math]::Ceiling(.95*$sorted.Count)-1];
      intervalMaxMs=$sorted[-1]}
}
# Record the tree state too: HEAD alone cannot identify a dirty checkout.
$checkout='unknown'; $dirty='unknown'; $gitError=''
try {
    $rev=@(& git -C $repo rev-parse --verify --quiet HEAD 2>$null)
    if($LASTEXITCODE -eq 0 -and $rev.Count -gt 0 -and $rev[0]){ $checkout=[string]$rev[0] }
    else { $gitError='git rev-parse failed' }
    $status=@(& git -C $repo status --porcelain 2>$null)
    if($LASTEXITCODE -eq 0){ $dirty=$status -join "`n" }
    else { $gitError=@($gitError,'git status failed' | Where-Object { $_ }) -join '; ' }
} catch { $gitError=[string]$_.Exception.Message }
Write-Host "Results: $root"
[ordered]@{sha256=(Get-FileHash -LiteralPath $exe).Hash;checkout=$checkout;dirty=$dirty;gitError=$gitError;rounds=$Rounds;operatingSystem=[Environment]::OSVersion.VersionString;profileScroll=[bool]$ProfileScroll;renderTrace=!$WithoutRenderTrace} | ConvertTo-Json | Set-Content (Join-Path $root "manifest.json")
for($n=1;$n -le $Rounds;$n++) {
    $profile=Join-Path $root "round-$n"
    $null=New-Item -ItemType Directory -Path $profile
    @{theme='dark';bloomIntensity='intense';volume=0;onboardingVersion=1;
      internetEnabled=$false;autoCheckUpdates=$false;enableDiscordRichPresence=$false;
      autoAnalyzeLibrary=$false;floatingPlayerEnabled=$false;downloadLyricsOnline=$false} |
      ConvertTo-Json | Set-Content -LiteralPath (Join-Path $profile 'v5-settings.json') -Encoding utf8
    $probeFile=Join-Path $profile '.qa-frame-count.json'
    $env:QT_QPA_PLATFORM='windows'; $env:QSG_RHI_BACKEND='d3d11'
    $env:CIACCO_QA_STARTUP_TIMING='1'; $env:QT_ASSUME_STDERR_HAS_CONSOLE='1'
    $env:QT_FORCE_STDERR_LOGGING='1'; $env:QT_MESSAGE_PATTERN='%{time HH:mm:ss.zzz} %{category}: %{message}'
    $env:QT_LOGGING_RULES=if($WithoutRenderTrace){'qt.scenegraph.time.renderloop=false'}else{'qt.scenegraph.time.renderloop=true'}
    $argsList=@('--app-data',('"'+$profile+'"'),'--no-agent-api','--no-sync','--no-audio',
                '--qa-frame-count','--qa-probe-ms=500','--import',('"'+$media+'"'))
    $launchUtc=[datetime]::UtcNow
    $clock=[Diagnostics.Stopwatch]::StartNew()
    $p=Start-Process -FilePath $exe -ArgumentList $argsList -PassThru -WindowStyle Normal -RedirectStandardError (Join-Path $profile 'qt.log') -RedirectStandardOutput (Join-Path $profile 'stdout.log')
    try {
        do {
            Start-Sleep -Milliseconds 100; $p.Refresh(); $probe=ReadProbe $probeFile
            if($p.HasExited -or $clock.Elapsed.TotalSeconds -gt 55){throw 'App failed to expose indexed D3D11 window'}
        } until($p.MainWindowHandle -and $probe -and $probe.exposed -and $probe.renderingOnD3D11 -and $probe.tracks -eq 416)
        $window=[System.Windows.Automation.AutomationElement]::FromHandle($p.MainWindowHandle)
        $null=Detect $window 'rail-songs'
        $covers=Join-Path $profile 'Cache/Covers'
        while (@(Get-ChildItem -LiteralPath $covers -Filter '*.jpg' -ErrorAction SilentlyContinue).Count -ne 104) {
            if($p.HasExited -or $clock.Elapsed.TotalSeconds -gt 55){throw 'Not all indexed covers available'}
            Start-Sleep -Milliseconds 50
        }
        $readyMs=$clock.Elapsed.TotalMilliseconds
        $writes=@(Get-ChildItem -LiteralPath $covers -Filter '*.jpg' -File | Sort-Object LastWriteTimeUtc)
        $coverFirst=($writes[0].LastWriteTimeUtc-$launchUtc).TotalMilliseconds
        $coverLast=($writes[-1].LastWriteTimeUtc-$launchUtc).TotalMilliseconds
        if($coverFirst -lt 0 -or $coverLast -gt ($readyMs+200)){throw 'Unexpected cover file timestamps'}
        # Idle reference after cold import. Exclude initial settling and window preparations.
        Start-Sleep -Milliseconds 1200
        $idleStart=Snap $p $clock
        Start-Sleep -Milliseconds 2100
        $idleEnd=Snap $p $clock
        $idle=[ordered]@{ms=$idleEnd.ms-$idleStart.ms;
          cpuOneCorePct=100*($idleEnd.cpu-$idleStart.cpu)/($idleEnd.ms-$idleStart.ms);
          privateMiB=$idleEnd.privateMiB;residentMiB=$idleEnd.residentMiB}
        $beforeAlbums=Snap $p $clock
        $albumCold=Navigation $window 'rail-albums' 'albumTile-0'
        $afterAlbums=Snap $p $clock
        $songCold=Navigation $window 'rail-songs' 'libraryTrack-0'
        $albumWarm=Navigation $window 'rail-albums' 'albumTile-0'
        $songWarm=Navigation $window 'rail-songs' 'libraryTrack-0'
        Start-Sleep -Milliseconds 750
        $row=(Detect $window 'libraryTrack-3').Current.BoundingRectangle
        $x=[int]($row.X+$row.Width/2); $y=[int]($row.Y+$row.Height/2)
        $scroll=Measure-Scroll $p $window $clock (($y -shl 16) -bor ($x -band 65535)) $probeFile
        $lastProbe=ReadProbe $probeFile
        $result=[ordered]@{round=$n;coverFirstMs=$coverFirst;coverLastMs=$coverLast;idle=$idle;indexedAndExposedMs=$readyMs;albumColdMs=$albumCold;albumWarmMs=$albumWarm;
           albumPrivateIncrementMiB=($afterAlbums.privateMiB-$beforeAlbums.privateMiB);songsColdMs=$songCold;songsWarmMs=$songWarm;scroll=$scroll;covers=104;tracks=416;
           dpr=$probe.dpr;width=$probe.width;height=$probe.height;screenHz=$probe.screenHz;exposed=$lastProbe.exposed;active=$lastProbe.active;
           logicalCpu=[Environment]::ProcessorCount}
    } finally {
        # Only our own Process handle and disposable profile. Never terminate by process name.
        if(!$p.HasExited){$null=$p.CloseMainWindow();if(!$p.WaitForExit(1500)){$p.Kill();$p.WaitForExit()}}
        $p.Dispose()
    }
    if(!$lastProbe.exposed -or !$lastProbe.active){throw 'Measured window lost visibility or focus'}
    if(!$WithoutRenderTrace){$result['render']=RenderStats $profile $scroll}
    $startup=@{}
    foreach($line in [IO.File]::ReadLines((Join-Path $profile '.qa-startup-timing.log'))) {
        if($line -match '^(first_frame|first_frame_private_kib|first_frame_resident_kib|core_ready) (\d+)$'){
            $startup[$Matches[1]]=[long]$Matches[2]
        }
    }
    if($startup.Count -ne 4){throw 'Incomplete first-frame/core probe'}
    $result['startup']=$startup
    $result | ConvertTo-Json -Depth 5 | Set-Content (Join-Path $profile 'result.json')
    Write-Host "Round $n OK: row $($scroll.firstRow) -> $($scroll.lastRow); render trace: $(!$WithoutRenderTrace)"
}

