param([Parameter(Mandatory)][string]$Executable,
      [ValidateRange(1,10)][int]$Rounds=3)
# Production executable; synthetic profiles only. Requires Windows PowerShell 7,
# Python 3, a visible Windows desktop and the Qt/MinGW runtime on PATH.
$ErrorActionPreference='Stop'
$exe=(Resolve-Path -LiteralPath $Executable).Path
$root=Join-Path ([IO.Path]::GetTempPath()) ('ciacco-artist-'+[guid]::NewGuid().ToString('N'))
$null=New-Item -Type Directory -Path $root
Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class ArtistBench {
    [StructLayout(LayoutKind.Sequential)] public struct P { public int x,y; public P(int a,int b){x=a;y=b;} }
    [DllImport("user32")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);
    [DllImport("user32")] static extern IntPtr WindowFromPoint(P pos);
    [DllImport("user32")] static extern IntPtr GetAncestor(IntPtr h,uint flag);
    [DllImport("user32")] static extern IntPtr GetDC(IntPtr hwnd);
    [DllImport("user32")] static extern int ReleaseDC(IntPtr hwnd,IntPtr dc);
    [DllImport("gdi32")] static extern uint GetPixel(IntPtr dc,int x,int y);
    [DllImport("user32")] public static extern bool SetWindowPos(IntPtr window,IntPtr order,int x,int y,int width,int height,uint flags);
    public static string sample = "";
    [DllImport("user32")] public static extern bool PostMessage(IntPtr hwnd,uint msg,IntPtr wp,IntPtr lp);
    // Test the *two ordered colors* of the synthetic sleeve, not the Image.Ready
    // property or any cache file. Never capture, persist or inspect other windows.
    public static bool Sleeve(IntPtr hwnd,int x,int y,int w,int h) {
        int mid=x+w/2, row=y+(int)(Math.Min(h,w)*.40);
        P left=new P(mid-(int)(w*.12),row), right=new P(mid+(int)(w*.20),row);
        if(GetAncestor(WindowFromPoint(left),2)!=hwnd || GetAncestor(WindowFromPoint(right),2)!=hwnd) {sample="occluded"; return false;}
        IntPtr dc=GetDC(IntPtr.Zero);
        try { uint a=GetPixel(dc,left.x,left.y),b=GetPixel(dc,right.x,right.y); sample=a.ToString("X6")+"/"+b.ToString("X6"); return Near(a,205,75,37) && Near(b,24,98,186); }
        finally { ReleaseDC(IntPtr.Zero,dc); }
    }
    static bool Near(uint b,int r,int g,int z) {
        return Math.Abs((int)(b&255)-r)<18 && Math.Abs((int)((b>>8)&255)-g)<18 && Math.Abs((int)((b>>16)&255)-z)<18;
    }
}
"@
function Find-Item($suffix,[int]$timeout=7000,[switch]$All,[string]$Name='') {
    $sw=[Diagnostics.Stopwatch]::StartNew()
    do {
        $found=$window.FindAll([Windows.Automation.TreeScope]::Descendants,[Windows.Automation.Condition]::TrueCondition)
        foreach($item in $found) {
            if(([string]$item.Current.AutomationId).EndsWith('.'+$suffix) -and ($All -or !$item.Current.IsOffscreen) -and
               (!$Name -or $item.Current.Name -eq $Name)){return $item}
        }
        if($timeout -gt 0){Start-Sleep -Milliseconds 12}
    } while($sw.ElapsedMilliseconds -lt $timeout)
    if($timeout){throw "UI element not found: $suffix '$Name'"}
}
function Invoke-ItemButton($item) {
    $item.GetCurrentPattern([Windows.Automation.InvokePattern]::Pattern).Invoke()
}
function Invoke-Measured($button,$target,[string]$Name=''){
    $sw=[Diagnostics.Stopwatch]::StartNew()
    Invoke-ItemButton $button
    $null=Find-Item $target -Name $Name
    return $sw.Elapsed.TotalMilliseconds
}
function Reveal($suffix){
    $wr=$window.Current.BoundingRectangle
    $x=[int]($wr.X+.79*$wr.Width); $y=[int]($wr.Y+.68*$wr.Height)
    for($i=0;$i -lt 32;$i++){
        $element=Find-Item $suffix 0 -All
        if($element){
            $q=$element.Current.BoundingRectangle
            if(!$element.Current.IsOffscreen -and $q.Width -gt 0 -and $q.Top -ge $wr.Top+50 -and $q.Bottom -le $wr.Bottom-110){return $element}
        }
        $step=-360
        if($element -and $q.Height -gt 0 -and $q.Top -lt $wr.Top+50){$step=120}
        if(![ArtistBench]::PostMessage($app.MainWindowHandle,0x20A,[intptr]($step -shl 16),[intptr](($y -shl 16) -bor $x))){throw 'Targeted wheel failed'}
        Start-Sleep -Milliseconds 90
    }
    throw "Control not visible after scrolling: $suffix"
}
Write-Host "Results: $root"
[ordered]@{sha256=(Get-FileHash $exe).Hash;rounds=$Rounds} | ConvertTo-Json | Set-Content (Join-Path $root 'manifest.json')
$env:QT_QPA_PLATFORM='windows'; $env:QSG_RHI_BACKEND='d3d11'
$null=[ArtistBench]::SetThreadDpiAwarenessContext([intptr](-4))
foreach($n in 1..$Rounds){foreach($mode in 'slow','failed','offline'){
    $path=Join-Path $root "$n-$mode"
    $profile=Join-Path $path 'profile'
    $server=Start-Process -FilePath python -ArgumentList @('-B',('"'+(Join-Path $PSScriptRoot 'artist_fixture.py')+'"'),('"'+$path+'"'),$mode) -WindowStyle Hidden -PassThru
    $app=$null
    try{
        $watch=[Diagnostics.Stopwatch]::StartNew()
        while(!(Test-Path (Join-Path $path 'port'))){
            if($server.HasExited -or $watch.Elapsed.TotalSeconds -gt 12){throw 'Synthetic provider did not start'}
            Start-Sleep -Milliseconds 30
        }
        $origin='http://127.0.0.1:'+[int](Get-Content (Join-Path $path 'port'))
        $argsList=@('--app-data',('"'+$profile+'"'),'--no-agent-api','--no-sync','--no-audio','--qa-frame-count','--qa-probe-ms=250','--import',('"'+(Join-Path $path 'media')+'"'))
        $app=Start-Process $exe -ArgumentList $argsList -PassThru -WindowStyle Normal -RedirectStandardError (Join-Path $path 'qt.log')
        $watch.Restart()
        do{
            if($app.HasExited -or $watch.Elapsed.TotalSeconds -gt 30){throw 'No exposed indexed D3D11 window'}
            Start-Sleep -Milliseconds 80; $app.Refresh()
            try{$probe=Get-Content (Join-Path $profile '.qa-frame-count.json') -Raw -ErrorAction Stop | ConvertFrom-Json}catch{$probe=$null}
        }until($app.MainWindowHandle -and $probe.exposed -and $probe.active -and $probe.renderingOnD3D11 -and $probe.tracks -eq 4)
        $window=[Windows.Automation.AutomationElement]::FromHandle($app.MainWindowHandle)
        if(![ArtistBench]::SetWindowPos($app.MainWindowHandle,[intptr](-1),0,0,0,0,0x53)){throw "Could not keep QA window visible"}
        $button=Find-Item 'rail-artists'
        $watch.Restart(); Invoke-ItemButton $button; $tile=Find-Item 'artistTile-0'
        $r=[ordered]@{round=$n;scenario=$mode;dpr=$probe.dpr;artistsMs=$watch.Elapsed.TotalMilliseconds}
        if($tile.Current.Name -notmatch 'Cuarteto'){throw 'Unexpected local artist'}
        $q=$tile.Current.BoundingRectangle
        while(![ArtistBench]::Sleeve($app.MainWindowHandle,$q.X,$q.Y,$q.Width,$q.Height)){
            if($watch.Elapsed.TotalSeconds -gt 8){throw "No synthetic sleeve pixels in exposed artist tile $q; marker $([ArtistBench]::sample)"}
            Start-Sleep -Milliseconds 10
        }
        $r.coverOnScreenMs=$watch.Elapsed.TotalMilliseconds
        $watch.Restart(); Invoke-ItemButton $tile; $null=Find-Item 'artistPlay'
        $r.localDetailMs=$watch.Elapsed.TotalMilliseconds
        if($mode -eq 'slow'){
            $check=Invoke-RestMethod "$origin/bench/seen"
            while($check.delayedActive -eq 0 -and $watch.Elapsed.TotalSeconds -lt 2){
                Start-Sleep -Milliseconds 15; $check=Invoke-RestMethod "$origin/bench/seen"
            }
            if($check.delayedActive -eq 0){throw 'Slow request never started'}
            $r.returnPendingMs=Invoke-Measured (Find-Item 'artistBack') 'artistTile-0'
            $tile=Find-Item 'artistTile-0'; $watch.Restart(); Invoke-ItemButton $tile
            $toggle=Find-Item 'artistBioToggle' 10000 -All
            $r.verifiedBioAvailableMs=$watch.Elapsed.TotalMilliseconds
            $toggle=Reveal 'artistBioToggle'
            $r.expandMs=Invoke-Measured $toggle 'artistBioToggle' 'Leer menos'
            $more=Reveal 'artistOnlineNextPage-fixture-nube-proof'
            $watch.Restart();Invoke-ItemButton $more
            $null=Find-Item 'artistOnlineTrack-fixture-nube-proof-cuarteto-nube-pagina-0-savePlaylist-open' 8000 -All
            $r.page0Ms=$watch.Elapsed.TotalMilliseconds
            $more=Reveal 'artistOnlineNextPage-fixture-nube-proof'
            $watch.Restart();Invoke-ItemButton $more
            $null=Find-Item 'artistOnlineTrack-fixture-nube-proof-cuarteto-nube-pagina-1-savePlaylist-open' 8000 -All
            $r.page1Ms=$watch.Elapsed.TotalMilliseconds
        }else{
            Start-Sleep -Milliseconds 850
            if($mode -eq 'failed' -and !(Invoke-RestMethod "$origin/bench/seen").catalog){throw 'No request observed in failure scenario'}
            if(Find-Item 'artistBioToggle' 0 -All){throw 'An unverified biography was rendered'}
        }
        $back=Find-Item 'rail-home';$watch.Restart();Invoke-ItemButton $back;$null=Find-Item 'homeShuffle';$r.returnHomeMs=$watch.Elapsed.TotalMilliseconds
        $r.requests=Invoke-RestMethod "$origin/bench/seen"
        if($r.requests.post -ne 0 -or ($mode -eq 'offline' -and ($r.requests.catalog+$r.requests.art+$r.requests.other) -ne 0)){throw 'Unexpected offline or media traffic'}
        $r | ConvertTo-Json -Depth 4 | Set-Content (Join-Path $path 'result.json')
        Write-Host "Round $n, $mode OK"
    }finally{
        if($app){if(!$app.HasExited){$null=$app.CloseMainWindow();if(!$app.WaitForExit(1600)){$app.Kill();$app.WaitForExit()}}; $app.Dispose()}
        if(!$server.HasExited){$server.Kill();$server.WaitForExit()};$server.Dispose()
    }
}}
