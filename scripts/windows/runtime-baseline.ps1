param([Parameter(Mandatory)][string]$Executable, [ValidateRange(4,30)][int]$Seconds=8, [switch]$Lite, [ValidateSet("offscreen","minimal","native")][string]$Platform="offscreen", [switch]$Frames,
      [ValidateSet(44100,48000,96000)][int]$SourceRate=48000, [switch]$VerifyEof)
$ErrorActionPreference='Stop'
$exe=(Resolve-Path -LiteralPath $Executable).Path
$root=Join-Path $env:TEMP ('ciacco-runtime-'+[guid]::NewGuid().ToString('N'))
$profile=Join-Path $root 'profile'; $media=Join-Path $root 'media'; $wave=Join-Path $media 'fixture.wav'
$p=$null
$desktop=$null
$oldEnv=@{}
foreach($k in 'QT_QPA_PLATFORM','QT_QUICK_BACKEND','QT_QPA_FONTDIR','QSG_RHI_BACKEND'){
    $oldEnv[$k]=[Environment]::GetEnvironmentVariable($k,'Process')
}
try {
    New-Item -ItemType Directory -Path $profile,$media | Out-Null
    # Required settings fields are filled explicitly for older builds too.
    $config=@{theme='dark'; accentColor='#dedede'; followAlbumCoverColor=$true; gaplessPlayback=$true;
              saveLyricsToLrc=$false; downloadArtistInformation=$false; internetEnabled=$false;
              autoCheckUpdates=$false; enableDiscordRichPresence=$false; onboardingVersion=1;
              autoAnalyzeLibrary=$false; downloadLyricsOnline=$false; volume=0.0; liteMode=$Lite.IsPresent}
    Set-Content -LiteralPath (Join-Path $profile 'v5-settings.json') -Encoding ascii -Value (ConvertTo-Json -InputObject $config -Compress)
    $fixtureSeconds=if($VerifyEof){$Seconds+6}else{45}
    $pcm=$SourceRate*2*$fixtureSeconds
    $writer=[IO.BinaryWriter]::new([IO.File]::OpenWrite($wave))
    try {
        $ascii=[Text.Encoding]::ASCII
        $writer.Write($ascii.GetBytes('RIFF')); $writer.Write([int](36+$pcm)); $writer.Write($ascii.GetBytes('WAVEfmt '))
        $writer.Write([int]16); $writer.Write([int16]1); $writer.Write([int16]1); $writer.Write([int]$SourceRate)
        $writer.Write([int]($SourceRate*2)); $writer.Write([int16]2); $writer.Write([int16]16)
        $writer.Write($ascii.GetBytes('data')); $writer.Write([int]$pcm); $writer.Write([byte[]]::new($pcm))
    } finally { $writer.Dispose() }

    $env:QT_QPA_FONTDIR=Join-Path $env:SystemRoot 'Fonts'
    $appArgs=@('--no-sync','--app-data',('"' + $profile + '"'),'--import',('"' + $media + '"'))
    if ($Frames) { $appArgs += '--qa-frame-count' }
    if (!('PrivateQaDesktop' -as [type])) { Add-Type -Path (Join-Path $PSScriptRoot 'PrivateQaDesktop.cs') }
    if ($Platform -eq 'native') {
        $env:QT_QPA_PLATFORM='windows'
        $env:QSG_RHI_BACKEND='d3d11'
        Remove-Item Env:QT_QUICK_BACKEND -ErrorAction SilentlyContinue
        $desktop=[PrivateQaDesktop]::new()
        $p=$desktop.Start($exe, ($appArgs -join ' '), (Split-Path -Parent $exe))
    } else {
        $env:QT_QPA_PLATFORM=$Platform
        $env:QT_QUICK_BACKEND='software'
        $p=Start-Process -FilePath $exe -WorkingDirectory (Split-Path -Parent $exe) -WindowStyle Hidden -PassThru -ArgumentList $appArgs
    }
    $marker=Join-Path $profile 'agent.json'
    $timeout=[DateTime]::UtcNow.AddSeconds(15)
    while (!(Test-Path -LiteralPath $marker) -and !$p.HasExited -and [DateTime]::UtcNow -lt $timeout) { Start-Sleep -Milliseconds 100 }
    if (!(Test-Path -LiteralPath $marker) -or $p.HasExited) { throw 'Temporary instance did not start' }
    $identity=Get-Content -LiteralPath $marker -Raw | ConvertFrom-Json
    if ($identity.pid -ne $p.Id -or $identity.port -lt 1024 -or $identity.port -gt 65535) { throw 'Unexpected owner or port' }
    $base="http://127.0.0.1:$($identity.port)/v1"
    $auth=@{ Authorization="Bearer $($identity.token)" }
    function Api($route,$body) {
        $params=@{ Uri="$base/$route"; Headers=$auth; TimeoutSec=3; NoProxy=$true }
        if ($null -ne $body) {
            $params.Method='Post'; $params.ContentType='application/json'; $params.Body=ConvertTo-Json -InputObject $body -Compress
        }
        $result=Invoke-RestMethod @params
        if ($null -ne $result.data) { return $result.data }
        return $result
    }
    $timeout=[DateTime]::UtcNow.AddSeconds(15)
    do {
        $info=Api 'status' $null
        if ($info.library.tracks -eq 1) { break }
        Start-Sleep -Milliseconds 300
    } while ([DateTime]::UtcNow -lt $timeout)
    if ($info.library.tracks -ne 1) { throw 'Synthetic track was not indexed' }
    $framePath=Join-Path $profile '.qa-frame-count.json'
    function FrameProbe {
        if ($Frames) { return Get-Content -LiteralPath $framePath -Raw | ConvertFrom-Json }
        return $null
    }
    function Phase($name) {
        $p.Refresh()
        $cpu=$p.TotalProcessorTime.TotalSeconds
        $threads=@{}
        foreach($thread in $p.Threads){
            try { $threads[$thread.Id]=$thread.TotalProcessorTime.TotalSeconds } catch { }
        }
        $firstThread=$p.Threads[0].Id
        $frame0=FrameProbe
        $elapsed=[Diagnostics.Stopwatch]::StartNew()
        $ws=@(); $private=@()
        for ($i=0; $i -lt $Seconds; ++$i) {
            Start-Sleep -Seconds 1
            $p.Refresh()
            $ws+=($p.WorkingSet64 / 1MB)
            $private+=($p.PrivateMemorySize64 / 1MB)
        }
        $frame1=FrameProbe
        $samples=foreach($thread in $p.Threads){
            if($threads.ContainsKey($thread.Id)){
                try {
                    [pscustomobject]@{ main=($thread.Id -eq $firstThread); name=[PrivateQaDesktop]::DescribeThread($thread.Id);
                        cpu_one_core_pct=[math]::Round(100*($thread.TotalProcessorTime.TotalSeconds-$threads[$thread.Id])/$elapsed.Elapsed.TotalSeconds,2) }
                } catch { }
            }
        }
        [ordered]@{
            busiest_threads=@($samples | Sort-Object cpu_one_core_pct -Descending | Select-Object -First 2)
            frames=if($frame1){$frame1.frames-$frame0.frames}else{$null};
            graphics_api=if($frame1){$frame1.graphicsApi}else{$null};
            window_active=if($frame1){$frame1.active}else{$null};
            active_clocks=if($frame1){ @($frame1.activeClocks | Sort-Object -Unique)}else{$null};
            phase=$name; cpu_one_core_pct=[math]::Round(100*($p.TotalProcessorTime.TotalSeconds-$cpu)/$elapsed.Elapsed.TotalSeconds,2)
            working_set_mib=[math]::Round(($ws|Measure-Object -Average).Average,2)
            private_mib=[math]::Round(($private|Measure-Object -Average).Average,2)
        }
    }
    $muted=Api 'playback/volume' @{volume=0}
    if ($muted.volume -ne 0) { throw 'Could not confirm application mute' }
    $confirmed=Get-Content -LiteralPath (Join-Path $profile 'v5-settings.json') -Raw | ConvertFrom-Json
    if ($confirmed.internetEnabled -ne $false -or $confirmed.enableDiscordRichPresence -ne $false -or
        $confirmed.onboardingVersion -ne 1 -or $confirmed.liteMode -ne $Lite.IsPresent) {
        throw 'Temporary settings were rejected; do not report this profile as the intended benchmark'
    }
    $warm=Api 'playback/play' @{path=$wave}
    if (!$warm.playing -or $warm.volume -ne 0) { throw 'Could not prepare muted fixture' }
    Start-Sleep -Seconds 2
    $paused=Api 'playback/pause' @{}
    if (!$paused.paused -or $paused.playing) { throw 'Could not verify paused fixture' }
    Start-Sleep -Seconds 5
    $idle=Phase 'paused'
    $start=Api 'playback/resume' @{}
    if (!$start.playing -or $start.volume -ne 0) { throw 'Synthetic playback or mute not confirmed' }
    Start-Sleep -Seconds 1
    $playing=Phase 'playing'
    $end=Api 'playback' $null
    if (!$end.playing -or $end.positionMs-$start.positionMs -lt 1000) { throw 'Playback clock did not advance' }
    if($VerifyEof){
        if($end.durationMs -lt ($fixtureSeconds*1000 - 30)){throw 'Expected the declared PCM duration'}
        $deadline=[DateTime]::UtcNow.AddSeconds(8)
        do {
            $final=Api 'playback' $null
            if(!$final.playing -and !$final.paused){break}
            Start-Sleep -Milliseconds 150
        } while([DateTime]::UtcNow -lt $deadline)
        if($final.playing -or $final.paused){throw 'PCM did not reach a natural EOF'}
    } else {
        $null=Api 'playback/pause' @{}
    }
    [ordered]@{
        sha256=(Get-FileHash -LiteralPath $exe).Hash; rendering_requested=if($Platform -eq "native"){"D3D11, private desktop"}else{"$Platform software"}; audio='native, silent PCM'
        source_rate_hz=$SourceRate; native_eof=if($VerifyEof){$true}else{$null};
        seconds_per_phase=$Seconds; lite=$Lite.IsPresent; idle=$idle; playing=$playing; playback_advanced_ms=($end.positionMs-$start.positionMs)
    } | ConvertTo-Json -Depth 4
} finally {
    # Only this script-owned process and its disposable QA profile.
    if ($p -and !$p.HasExited) { $p.Kill(); $p.WaitForExit() }
    if ($desktop) { $desktop.Dispose() }
    foreach($k in $oldEnv.Keys){[Environment]::SetEnvironmentVariable($k,$oldEnv[$k],'Process')}
    if (Test-Path -LiteralPath $root) {
        $resolved=(Resolve-Path -LiteralPath $root).Path
        $parent=(Resolve-Path -LiteralPath $env:TEMP).Path
        $links=Get-ChildItem -LiteralPath $resolved -Recurse -Force | Where-Object {($_.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0}
        if ((Split-Path -Parent $resolved) -ne $parent -or (Split-Path -Leaf $resolved) -notmatch '^ciacco-runtime-[0-9a-f]{32}$' -or $links) {
            throw 'Refusing to delete unexpected fixture directory'
        }
        Remove-Item -LiteralPath $resolved -Recurse -Force
    }
}
