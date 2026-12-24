param(
    [Parameter(Mandatory)][string]$Executable,
    [Parameter(Mandatory)][string]$Profile,
    [string]$OutputDir = (Join-Path $PSScriptRoot 'smoke-output'),
    [ValidateRange(960, 1920)][int]$Width = 1280,
    [ValidateRange(620, 1200)][int]$Height = 800,
    [ValidateSet('', 'dark', 'light')][string]$Theme = '',
    [switch]$QtReference,
    [switch]$VariedCovers
)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class CiaccoSmokeWin32 {
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
    [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
    [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr h, ref POINT p);
    [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr value);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int cx, int cy, uint flags);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint msg, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern uint MapVirtualKey(uint code, uint mapType);
    [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassName(IntPtr h, System.Text.StringBuilder text, int count);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, System.Text.StringBuilder text, int count);
}
'@

$oldDpi = [CiaccoSmokeWin32]::SetThreadDpiAwarenessContext([intptr](-4))
$exe = (Resolve-Path -LiteralPath $Executable).Path
$template = (Resolve-Path -LiteralPath $Profile).Path
$output = [IO.Path]::GetFullPath($OutputDir)
$null = New-Item -ItemType Directory -Path $output -Force
$tempBase = [IO.Path]::GetFullPath($env:TEMP).TrimEnd('\') + '\'
$workProfile = Join-Path $env:TEMP ("ciacco-ui-smoke-" + [guid]::NewGuid().ToString('N').Substring(0, 10))
$exitCode = 1
$process = $null

function Wait-Window($proc, [int]$seconds) {
    $limit = (Get-Date).AddSeconds($seconds)
    while ((Get-Date) -lt $limit -and -not $proc.HasExited) {
        try { $proc.Refresh() } catch { break }
        $candidate = $proc.MainWindowHandle
        if ($candidate -ne [intptr]::Zero) {
            $rect = [CiaccoSmokeWin32+RECT]::new()
            if ([CiaccoSmokeWin32]::GetClientRect($candidate, [ref]$rect) -and
                $rect.Right -gt 100 -and $rect.Bottom -gt 100) {
                return $candidate
            }
        }
        Start-Sleep -Milliseconds 100
    }
    return [intptr]::Zero
}

function Get-WindowIdentity([IntPtr]$hwnd) {
    if ($hwnd -eq [intptr]::Zero) { return 'none' }
    $class = [Text.StringBuilder]::new(256)
    $title = [Text.StringBuilder]::new(256)
    $null = [CiaccoSmokeWin32]::GetClassName($hwnd, $class, $class.Capacity)
    $null = [CiaccoSmokeWin32]::GetWindowText($hwnd, $title, $title.Capacity)
    return "$class::$title"
}

function Ensure-Foreground([IntPtr]$hwnd) {
    if ([CiaccoSmokeWin32]::GetForegroundWindow() -ne $hwnd) {
        $null = [CiaccoSmokeWin32]::SetForegroundWindow($hwnd)
        Start-Sleep -Milliseconds 150
    }
    $foreground = [CiaccoSmokeWin32]::GetForegroundWindow()
    if ($foreground -ne $hwnd) {
        Add-Content -LiteralPath (Join-Path $output 'foreground.log') -Encoding utf8 `
            -Value "otro primer plano: $(Get-WindowIdentity $foreground)"
    }
}

function Save-Client([IntPtr]$hwnd, [string]$name) {
    Ensure-Foreground $hwnd
    $null = [CiaccoSmokeWin32]::SetWindowPos($hwnd, [intptr](-1), 0, 0, 0, 0, 0x13)
    Start-Sleep -Milliseconds 140
    $rect = [CiaccoSmokeWin32+RECT]::new()
    $origin = [CiaccoSmokeWin32+POINT]::new()
    $null = [CiaccoSmokeWin32]::GetClientRect($hwnd, [ref]$rect)
    $null = [CiaccoSmokeWin32]::ClientToScreen($hwnd, [ref]$origin)
    $clientWidth = $rect.Right - $rect.Left
    $clientHeight = $rect.Bottom - $rect.Top
    if ($clientWidth -le 0 -or $clientHeight -le 0) { throw "Cliente vacío para $name" }
    $bitmap = [Drawing.Bitmap]::new($clientWidth, $clientHeight)
    $graphics = [Drawing.Graphics]::FromImage($bitmap)
    try {
        $graphics.CopyFromScreen($origin.X, $origin.Y, 0, 0, $bitmap.Size)
        $path = Join-Path $output $name
        $bitmap.Save($path, [Drawing.Imaging.ImageFormat]::Png)
        Write-Output "capture $name ${clientWidth}x${clientHeight}"
    } finally {
        $graphics.Dispose()
        $bitmap.Dispose()
    }
}

function Send-Click([IntPtr]$hwnd, [int]$x, [int]$y) {
    Ensure-Foreground $hwnd
    $scale = [CiaccoSmokeWin32]::GetDpiForWindow($hwnd) / 96.0
    $px = [int][Math]::Round($x * $scale)
    $py = [int][Math]::Round($y * $scale)
    $lp = [intptr](($py -shl 16) -bor ($px -band 0xffff))
    $null = [CiaccoSmokeWin32]::PostMessage($hwnd, 0x0200, [intptr]0, $lp)
    $null = [CiaccoSmokeWin32]::PostMessage($hwnd, 0x0201, [intptr]1, $lp)
    Start-Sleep -Milliseconds 50
    $null = [CiaccoSmokeWin32]::PostMessage($hwnd, 0x0202, [intptr]0, $lp)
    Start-Sleep -Milliseconds 350
}

function Move-CursorToClient([IntPtr]$hwnd, [int]$x, [int]$y) {
    Ensure-Foreground $hwnd
    $scale = [CiaccoSmokeWin32]::GetDpiForWindow($hwnd) / 96.0
    $origin = [CiaccoSmokeWin32+POINT]::new()
    $null = [CiaccoSmokeWin32]::ClientToScreen($hwnd, [ref]$origin)
    $null = [CiaccoSmokeWin32]::SetCursorPos(
        $origin.X + [int][Math]::Round($x * $scale),
        $origin.Y + [int][Math]::Round($y * $scale))
    Start-Sleep -Milliseconds 180
}

function Send-Key([IntPtr]$hwnd, [int]$vk) {
    Ensure-Foreground $hwnd
    $scan = [int][CiaccoSmokeWin32]::MapVirtualKey([uint32]$vk, 0)
    $lp = [intptr](1 -bor (($scan -band 0xff) -shl 16))
    $null = [CiaccoSmokeWin32]::PostMessage($hwnd, 0x0100, [intptr]$vk, $lp)
    Start-Sleep -Milliseconds 40
    $up = [intptr]([int64]$lp -bor 0xc0000000)
    $null = [CiaccoSmokeWin32]::PostMessage($hwnd, 0x0101, [intptr]$vk, $up)
    Start-Sleep -Milliseconds 350
}

function Send-Text([IntPtr]$hwnd, [string]$value) {
    Ensure-Foreground $hwnd
    foreach ($char in $value.ToCharArray()) {
        $vk = if ($char -eq ' ') { 0x20 } else { [int][char]::ToUpperInvariant($char) }
        $scan = [int][CiaccoSmokeWin32]::MapVirtualKey([uint32]$vk, 0)
        $lp = [intptr](1 -bor (($scan -band 0xff) -shl 16))
        $null = [CiaccoSmokeWin32]::PostMessage($hwnd, 0x0100, [intptr]$vk, $lp)
        Start-Sleep -Milliseconds 35
        $up = [intptr]([int64]$lp -bor 0xc0000000)
        $null = [CiaccoSmokeWin32]::PostMessage($hwnd, 0x0101, [intptr]$vk, $up)
        Start-Sleep -Milliseconds 90
    }
    Start-Sleep -Milliseconds 250
}

function Set-SmokeTheme([string]$profile, [string]$theme) {
    if (-not $theme) { return }
    $settingsPath = Join-Path $profile 'v5-settings.json'
    if (-not (Test-Path -LiteralPath $settingsPath)) { return }
    $settings = Get-Content -LiteralPath $settingsPath -Raw | ConvertFrom-Json
    $settings | Add-Member -NotePropertyName theme -NotePropertyValue $theme -Force
    $settings | ConvertTo-Json -Depth 20 | Set-Content -LiteralPath $settingsPath -Encoding utf8
}

function New-VariedCovers([string]$profile) {
    $coverDir = Join-Path $profile 'Cache\Covers'
    if (-not (Test-Path -LiteralPath $coverDir)) { return }
    $palettes = @(
        @('#7b1e3a', '#210b17', '#f4a261'),
        @('#123c57', '#08131d', '#67e8f9'),
        @('#52351c', '#17100a', '#facc15'),
        @('#263a69', '#0d1024', '#93c5fd'),
        @('#71233f', '#210c18', '#fda4af'),
        @('#1f5c4d', '#0a1f1a', '#5eead4'),
        @('#5b2b6b', '#190d21', '#d8b4fe'),
        @('#7a3b1e', '#211008', '#fdba74'),
        @('#334155', '#0b1120', '#cbd5e1'),
        @('#155e75', '#08222b', '#a5f3fc'),
        @('#7f1d1d', '#220909', '#fca5a5'),
        @('#365314', '#111a07', '#bef264')
    )
    $generatedDir = Join-Path $profile 'visual-covers'
    $null = New-Item -ItemType Directory -Path $generatedDir -Force
    $generated = @()
    for ($index = 0; $index -lt $palettes.Count; $index++) {
        $palette = $palettes[$index]
        $c1 = [Drawing.ColorTranslator]::FromHtml($palette[0])
        $c2 = [Drawing.ColorTranslator]::FromHtml($palette[1])
        $accent = [Drawing.ColorTranslator]::FromHtml($palette[2])
        $bitmap = [Drawing.Bitmap]::new(640, 640)
        $graphics = [Drawing.Graphics]::FromImage($bitmap)
        try {
            $graphics.SmoothingMode = [Drawing.Drawing2D.SmoothingMode]::AntiAlias
            $rect = [Drawing.Rectangle]::new(0, 0, 640, 640)
            $brush = [Drawing.Drawing2D.LinearGradientBrush]::new($rect, $c1, $c2, 48.0)
            try { $graphics.FillRectangle($brush, $rect) } finally { $brush.Dispose() }
            $halo = [Drawing.SolidBrush]::new([Drawing.Color]::FromArgb(84, $accent))
            try {
                $graphics.FillEllipse($halo, 250 + (($index % 3) - 1) * 55, 95 + ($index % 4) * 22, 310, 310)
                $graphics.FillEllipse($halo, -90, 310, 250, 250)
            } finally { $halo.Dispose() }
            $band = [Drawing.SolidBrush]::new([Drawing.Color]::FromArgb(150, 5, 5, 8))
            try { $graphics.FillRectangle($band, 0, 470, 640, 170) } finally { $band.Dispose() }
            $titleFont = [Drawing.Font]::new('Segoe UI', 42, [Drawing.FontStyle]::Bold, [Drawing.GraphicsUnit]::Pixel)
            $subFont = [Drawing.Font]::new('Segoe UI', 20, [Drawing.FontStyle]::Regular, [Drawing.GraphicsUnit]::Pixel)
            $ink = [Drawing.SolidBrush]::new([Drawing.Color]::FromArgb(238, 245, 245, 248))
            $muted = [Drawing.SolidBrush]::new([Drawing.Color]::FromArgb(190, 215, 215, 222))
            try {
                $graphics.DrawString('Ciacco', $titleFont, $ink, 34, 488)
                $graphics.DrawString(("Sesión {0:d2}" -f ($index + 1)), $subFont, $muted, 38, 548)
            } finally {
                $titleFont.Dispose(); $subFont.Dispose(); $ink.Dispose(); $muted.Dispose()
            }
            $path = Join-Path $generatedDir ("cover-{0:d2}.jpg" -f $index)
            $bitmap.Save($path, [Drawing.Imaging.ImageFormat]::Jpeg)
            $generated += $path
        } finally {
            $graphics.Dispose()
            $bitmap.Dispose()
        }
    }
    $covers = @(Get-ChildItem -LiteralPath $coverDir -File -Filter '*.jpg')
    for ($index = 0; $index -lt $covers.Count; $index++) {
        Copy-Item -LiteralPath $generated[$index % $generated.Count] -Destination $covers[$index].FullName -Force
    }
    Write-Output "varied covers: $($covers.Count) archivos"
}

function Add-EightLineLyrics([string]$profile) {
    $sqlite = Get-Command sqlite3 -ErrorAction SilentlyContinue
    if (-not $sqlite) { return }
    $db = Join-Path $profile 'ciacco-v5.db'
    if (-not (Test-Path -LiteralPath $db)) { return }
    $trackPath = (& $sqlite.Source $db "select Path from Track where TrackID=1 limit 1;" | Select-Object -First 1)
    if (-not $trackPath -or -not (Test-Path -LiteralPath $trackPath)) { return }
    $media = Join-Path $profile 'smoke-media'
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
    Write-Output 'lyrics fixture: 8 versos sincronizados'
}

try {
    Copy-Item -LiteralPath $template -Destination $workProfile -Recurse
    foreach ($staleName in @('agent.json', 'v5-session.json', '.ciacco-profile.lock', '.ciacco-desktop-v5.lock')) {
        $stale = Join-Path $workProfile $staleName
        if (Test-Path -LiteralPath $stale) {
            [IO.File]::Delete((Resolve-Path -LiteralPath $stale).Path)
        }
    }
    Set-SmokeTheme $workProfile $Theme
    if ($VariedCovers) { New-VariedCovers $workProfile }
    Add-EightLineLyrics $workProfile
    $stdout = Join-Path $output 'stdout.log'
    $stderr = Join-Path $output 'stderr.log'
    $arguments = if ($QtReference) {
        Set-Content -LiteralPath (Join-Path $workProfile 'shell.ini') -Value "[bounds]`nmain\x=30`nmain\y=4`nmain\width=$Width`nmain\height=$Height"
        @('--app-data', "`"$workProfile`"", '--no-sync', '--no-agent-api')
    } else {
        @('--profile', "`"$workProfile`"", '--width', "$Width", '--height', "$Height", '--smoke-ms', '90000')
    }
    $process = Start-Process -FilePath $exe -ArgumentList $arguments -PassThru -WindowStyle Hidden -RedirectStandardOutput $stdout -RedirectStandardError $stderr
    $hwnd = Wait-Window $process 45
    if ($hwnd -eq [intptr]::Zero) {
        if (-not $process.HasExited) { Stop-Process -Id $process.Id -Force }
        throw "No apareció la ventana de Ciacco. $(Get-Content -LiteralPath $stderr -Raw -ErrorAction SilentlyContinue)"
    }
    $compact = $Width -le 1000
    $sideX = if ($compact) { 32 } else { 100 }
    $albumsY = if ($compact) { 179 } else { 239 }
    $songsY = if ($compact) { 269 } else { 319 }
    $artistsY = if ($compact) { 224 } else { 279 }
    $sidebarWidth = if ($compact) { 64 } else { 216 }
    $sidebarHeight = $Height - 88
    $sidebarFooterHeight = if ($compact) { 103 } else { 92 }
    $pinnedFirstY = $sidebarHeight - $sidebarFooterHeight + 6
    $pinnedRowHeight = if ($compact) { 44 } else { 38 }
    $pinnedSpacing = if ($compact) { 1 } else { 2 }
    $settingsY = [int][Math]::Round($pinnedFirstY + $pinnedRowHeight + $pinnedSpacing + $pinnedRowHeight / 2.0)
    $stageWidth = $Width - $sidebarWidth
    $settingsContent = [Math]::Min($stageWidth - 2 * [Math]::Round($stageWidth * 0.035), 1240)
    $settingsRight = $sidebarWidth + ($stageWidth + $settingsContent) / 2.0
    if ($settingsContent -ge 1020) {
        $settingsRight -= ($settingsContent + [Math]::Min(34, [Math]::Round($stageWidth * 0.022))) / 2.0
    }
    $darkX = [int][Math]::Round($settingsRight - 293)
    $lightX = [int][Math]::Round($settingsRight - 174)
    $searchX = if ($compact) { 32 } else { 100 }
    $searchY = if ($compact) { 86 } else { 84 }
    $queueX = $Width - $(if ($compact) { 199 } else { 223 })
    $queueY = $Height - 44
    $gutter = [Math]::Max(28.0, [Math]::Min(72.0, $Width * 0.04))
    $columnGap = [Math]::Max(32.0, $gutter)
    $columnInset = [Math]::Max(20.0, [Math]::Min(40.0, $Width * 0.025))
    $bodyWidth = $Width - 2 * $gutter
    $heroWidth = ($bodyWidth - $columnGap) / 2.1
    $paneX = $gutter + $heroWidth + $columnGap + $columnInset + 1.0
    $tabsX = $paneX + 13.0
    $letraX = [int][Math]::Round($tabsX + 29.0)
    $colaX = [int][Math]::Round($tabsX + 58.0 + 2.0 + 26.0)
    $bodyTop = 50.0
    $bodyHeight = $Height - 28.0 - $bodyTop
    $coverSize = [Math]::Max(128.0, [Math]::Floor([Math]::Min(
        [Math]::Min(492.0, $heroWidth - 28.0),
        [Math]::Min($bodyHeight - 304.0, $Height * 0.47))))
    $innerWidth = [Math]::Min([Math]::Max($coverSize, 288.0), $heroWidth)
    $innerX = $gutter + ($heroWidth - $innerWidth) / 2.0
    $coverY = $bodyTop + [Math]::Max(8.0, $bodyHeight - ($coverSize + 255.0)) * 0.5
    $metaY = $coverY + $coverSize + 26.0
    $controlsY = $metaY + 94.0
    $nowVolumeX = [int][Math]::Round($innerX + $innerWidth * 0.5 + 17.0)
    $nowVolumeY = [int][Math]::Round($controlsY + 117.0)
    $nowSeekX = [int][Math]::Round($innerX + $innerWidth * 0.5)
    $nowSeekY = [int][Math]::Round($controlsY + 74.0)
    $dockCoverX = if ($compact) { 42 } else { 44 }
    $dockCoverY = $Height - 44
    if ($QtReference) {
        $scale = [CiaccoSmokeWin32]::GetDpiForWindow($hwnd) / 96.0
        $null = [CiaccoSmokeWin32]::SetWindowPos($hwnd, [intptr](-1), 0, 0, [int]($Width * $scale), [int]($Height * $scale), 0x40)
    }
    # Debug builds can still be finishing library/cover startup here. Release
    # settles sooner, but the capture point must be deterministic for both.
    Move-CursorToClient $hwnd 4 4
    Start-Sleep -Milliseconds 3500
    Save-Client $hwnd '01-home.png'
    Send-Click $hwnd $sideX $albumsY
    Start-Sleep -Milliseconds 550
    Move-CursorToClient $hwnd 4 4
    Save-Client $hwnd '02-albums.png'
    Send-Click $hwnd $sideX $artistsY
    Start-Sleep -Milliseconds 1200
    Move-CursorToClient $hwnd 4 4
    Save-Client $hwnd '03b-artists.png'
    Send-Click $hwnd $sideX $settingsY
    Move-CursorToClient $hwnd 4 4
    Save-Client $hwnd '07-settings.png'
    if (-not $QtReference) {
        Send-Click $hwnd ($Width - 163) 70
        Send-Text $hwnd 'audio'
        Save-Client $hwnd '07b-settings-search.png'
        Send-Key $hwnd 0x1B
        $startLight = $Theme -eq 'light'
        Send-Click $hwnd $(if ($startLight) { $darkX } else { $lightX }) 220
        Save-Client $hwnd $(if ($startLight) { '08-settings-dark.png' } else { '08-settings-light.png' })
        Send-Click $hwnd $(if ($startLight) { $lightX } else { $darkX }) 220
    }
    Send-Click $hwnd $searchX $searchY
    Send-Text $hwnd 'pista 001'
    Start-Sleep -Milliseconds 500
    Save-Client $hwnd '09-search.png'
    if (-not $QtReference -and -not $compact) {
        Send-Click $hwnd 185 $searchY
        Start-Sleep -Milliseconds 200
        Save-Client $hwnd '09b-search-cleared.png'
    }
    Send-Key $hwnd 0x1B
    Send-Click $hwnd $sideX $songsY
    Move-CursorToClient $hwnd 4 4
    Save-Client $hwnd '03-songs.png'
    if (-not $QtReference) {
        Send-Click $hwnd ($sidebarWidth + 340) 107
        Send-Text $hwnd 'pista 001'
        Save-Client $hwnd '03c-filter.png'
        Send-Key $hwnd 0x1B
    }
    Send-Click $hwnd ($sidebarWidth + 94) 208
    Start-Sleep -Milliseconds 1800
    Move-CursorToClient $hwnd 4 4
    Save-Client $hwnd '10-playing.png'
    Send-Click $hwnd $dockCoverX $dockCoverY
    Save-Client $hwnd '04-now-playing.png'
    $coverCursorX = [int][Math]::Round($innerX + $innerWidth * 0.5)
    $coverCursorY = [int][Math]::Round($coverY + $coverSize * 0.5)
    Move-CursorToClient $hwnd $coverCursorX $coverCursorY
    # Qt's reference captures this hover while verse two is still active.
    # Keep the hover settle short so the lyric scene doesn't advance a verse.
    Start-Sleep -Milliseconds 350
    Save-Client $hwnd '05-now-lyrics.png'
    if (-not $QtReference -and -not $compact) {
        $reactionY = [int][Math]::Round($metaY + 20)
        $dislikeX = [int][Math]::Round($innerX + 187)
        Send-Click $hwnd $dislikeX $reactionY
        Save-Client $hwnd '05g-now-dislike.png'
        Send-Click $hwnd $dislikeX $reactionY
    }
    if (-not $QtReference) {
        Send-Key $hwnd 0x1B
        Send-Key $hwnd 0x46
        Save-Client $hwnd '04b-now-keyboard.png'
        Send-Key $hwnd 0x4C
    }
    Send-Click $hwnd $colaX 67
    # The Qt reference waits in NowPlaying's resting state on the queue tab:
    # park the pointer outside chrome, let the 1600 ms delay + 295 ms cover
    # expansion settle, then capture the same state. The title bar centre is
    # empty; (4, 4) would hover the shell's back button.
    Move-CursorToClient $hwnd ([int]($Width / 2)) 10
    Start-Sleep -Milliseconds 2250
    Save-Client $hwnd '05b-now-queue.png'
    if (-not $QtReference) {
        Send-Click $hwnd ($colaX + 50) 67
        Move-CursorToClient $hwnd $coverCursorX $coverCursorY
        Start-Sleep -Milliseconds 320
        Save-Client $hwnd '05f-now-artist.png'
    }
    Send-Click $hwnd $letraX 67
    Move-CursorToClient $hwnd $coverCursorX $coverCursorY
    Start-Sleep -Milliseconds 320
    if (-not $QtReference) {
        Send-Click $hwnd $nowVolumeX $nowVolumeY
        Move-CursorToClient $hwnd $coverCursorX $coverCursorY
        Save-Client $hwnd '05c-now-volume.png'
        Send-Click $hwnd $nowVolumeX $nowVolumeY
        Send-Click $hwnd $nowSeekX $nowSeekY
        Move-CursorToClient $hwnd $coverCursorX $coverCursorY
        Save-Client $hwnd '05d-now-seek.png'
    }
    Send-Key $hwnd 0x1B
    Send-Click $hwnd ($queueX - 84) $queueY
    Save-Client $hwnd '05e-sleep.png'
    Send-Key $hwnd 0x1B
    Send-Click $hwnd $queueX $queueY
    Save-Client $hwnd '06-queue.png'
    if (-not $QtReference) {
        $queuePanelX = $Width - 326
        $playlistsBefore = @(Get-ChildItem -LiteralPath (Join-Path $workProfile 'Playlists') -File -Recurse -ErrorAction SilentlyContinue).Count
        Send-Click $hwnd ($queuePanelX + 176) 61
        Start-Sleep -Milliseconds 200
        Save-Client $hwnd '06b-queue-save.png'
        Send-Text $hwnd 'Lista smoke'
        Save-Client $hwnd '06c-queue-save-name.png'
        Send-Key $hwnd 0x0D
        Start-Sleep -Milliseconds 250
        $savedPlaylists = @(Get-ChildItem -LiteralPath (Join-Path $workProfile 'Playlists') -File -Recurse -ErrorAction SilentlyContinue)
        if ($savedPlaylists.Count -le $playlistsBefore) { throw 'Guardar cola no creó una lista en el perfil temporal' }
        Save-Client $hwnd '06d-queue-saved.png'
        Send-Click $hwnd ($queuePanelX + 248) 61
        Start-Sleep -Milliseconds 300
        Save-Client $hwnd '06e-queue-cleared.png'
    }
    if ($QtReference) {
        Send-Click $hwnd ($Width - 23) 22
    } else {
        $null = [CiaccoSmokeWin32]::PostMessage($hwnd, 0x0010, [intptr]0, [intptr]0)
    }
    if (-not $process.WaitForExit(5000)) {
        Stop-Process -Id $process.Id -Force
        throw 'La aplicación no cerró tras WM_CLOSE'
    }
    $exitCode = $process.ExitCode
    if ($exitCode -ne 0) { throw "Salida $exitCode" }
    Write-Output "smoke ok: $($process.ExitCode)"
} finally {
    if ($null -ne $process -and -not $process.HasExited) {
        Stop-Process -Id $process.Id -Force -ErrorAction SilentlyContinue
        $null = $process.WaitForExit(3000)
    }
    if (Test-Path -LiteralPath $workProfile) {
        $resolvedWork = [IO.Path]::GetFullPath($workProfile)
        if ($resolvedWork.StartsWith($tempBase, [StringComparison]::OrdinalIgnoreCase) -and
            (Split-Path $resolvedWork -Leaf) -like 'ciacco-ui-smoke-*') {
            Start-Sleep -Milliseconds 250
            for ($attempt = 0; $attempt -lt 6; $attempt++) {
                try {
                    Get-ChildItem -LiteralPath $resolvedWork -File -Recurse -Force |
                        ForEach-Object { [IO.File]::Delete($_.FullName) }
                    Get-ChildItem -LiteralPath $resolvedWork -Directory -Recurse -Force |
                        Sort-Object { $_.FullName.Length } -Descending |
                        ForEach-Object { [IO.Directory]::Delete($_.FullName, $false) }
                    [IO.Directory]::Delete($resolvedWork, $false)
                    break
                } catch {
                    if ($attempt -eq 5) { throw }
                    Start-Sleep -Milliseconds 200
                }
            }
        }
    }
    $null = [CiaccoSmokeWin32]::SetThreadDpiAwarenessContext($oldDpi)
}
