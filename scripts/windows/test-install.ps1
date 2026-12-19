# Smoke-test a first install in the disposable Windows CI user account.
param([Parameter(Mandatory)][string]$Executable)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_OS -ne 'Windows' -or
    $env:RUNNER_ENVIRONMENT -ne 'github-hosted' -or -not $env:RUNNER_TEMP) {
    throw 'Run this check only on a GitHub-hosted Windows runner.'
}

function Invoke-CheckedProcess {
    param([Diagnostics.ProcessStartInfo]$Info, [int]$TimeoutSeconds)

    $Info.UseShellExecute = $false
    $process = [Diagnostics.Process]::Start($Info)
    try {
        if (-not $process.WaitForExit($TimeoutSeconds * 1000)) {
            $process.Kill($true)
            throw "Timed out after ${TimeoutSeconds}s: $($Info.FileName)"
        }
        if ($process.ExitCode -ne 0) {
            throw "$($Info.FileName) exited with code $($process.ExitCode)."
        }
    } finally {
        $process.Dispose()
    }
}

$exe = (Resolve-Path -LiteralPath $Executable).Path
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Ciacco-v5'
$link = Join-Path ([Environment]::GetFolderPath('Programs')) 'Ciacco v5.lnk'
$defaultInstall = Join-Path $env:LOCALAPPDATA 'Programs\Ciacco-v5'
foreach ($path in $key, $link, $defaultInstall) {
    if (Test-Path -LiteralPath $path) {
        throw "Not a clean v5 installation: $path already exists."
    }
}

# NSIS is not supplied on Windows Server 2025. Pin the portable distribution.
# https://sourceforge.net/projects/nsis/files/NSIS%203/3.13/nsis-3.13.zip/download
$nsisHash = 'ba63dffc4410ee89193e1cb5a41989991bd77c61068da17e3156d136b7b0b3d8'
$work = Join-Path $env:RUNNER_TEMP ('cv5-' + [guid]::NewGuid().ToString('N').Substring(0, 8))
New-Item -ItemType Directory -Path $work | Out-Null
$zip = Join-Path $work 'nsis-3.13.zip'
curl.exe --fail --location --silent --show-error --retry 2 --retry-max-time 90 --connect-timeout 15 --max-time 90 --output $zip 'https://downloads.sourceforge.net/project/nsis/NSIS%203/3.13/nsis-3.13.zip'
if ($LASTEXITCODE -ne 0) { throw 'Could not download portable NSIS.' }
if ((Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash -ne $nsisHash) {
    throw 'Portable NSIS SHA-256 mismatch.'
}
Expand-Archive -LiteralPath $zip -DestinationPath $work
$makensis = Join-Path $work 'nsis-3.13\makensis.exe'
$setup = Join-Path $work 'setup.exe'
& python -I "$PSScriptRoot/package.py" $exe --makensis $makensis --output $setup
if ($LASTEXITCODE -ne 0) { throw 'Ciacco installer build failed.' }
if ((Get-AuthenticodeSignature -LiteralPath $setup).Status -ne 'NotSigned') {
    throw 'Expected an unsigned test installer.'
}

$install = Join-Path $work 'app'
$installer = [Diagnostics.ProcessStartInfo]::new($setup)
# NSIS requires /D to be last and unquoted, even if the path contains spaces.
$installer.Arguments = "/S /D=$install"
Invoke-CheckedProcess $installer 90

$installedExe = Join-Path $install 'ciacco_desktop.exe'
$uninstaller = Join-Path $install 'Uninstall.exe'
foreach ($path in $installedExe, $uninstaller, (Join-Path $install 'platforms\qwindows.dll'), $link) {
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { throw "Missing $path" }
}
$exeHash = (Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash
if ((Get-FileHash -LiteralPath $installedExe -Algorithm SHA256).Hash -ne $exeHash) {
    throw 'Installed executable differs from the build.'
}
$version = & python -I -c 'import sys, tomllib; print(tomllib.load(open(sys.argv[1], "rb"))["package"]["version"])' "$PSScriptRoot/../../crates/desktop-ffi/Cargo.toml"
if ($LASTEXITCODE -ne 0) { throw 'Could not read the native app version.' }
$registration = Get-ItemProperty -LiteralPath $key
if ($registration.DisplayName -ne 'Ciacco v5' -or $registration.DisplayVersion -ne $version -or
    $registration.UninstallString -ne ('"{0}"' -f $uninstaller)) {
    throw 'Unexpected HKCU uninstall registration.'
}
$shortcut = (New-Object -ComObject WScript.Shell).CreateShortcut($link)
if ($shortcut.TargetPath -ne $installedExe) { throw 'Unexpected Start Menu shortcut target.' }

$appData = Join-Path $work 'profile'
$launch = [Diagnostics.ProcessStartInfo]::new($installedExe)
$launch.WorkingDirectory = $install
foreach ($name in @($launch.Environment.Keys)) {
    if ($name -match '^(QT_|QML)') { $null = $launch.Environment.Remove($name) }
}
$launch.Environment['PATH'] = Join-Path $env:SystemRoot 'System32'
$launch.Environment['QT_QPA_PLATFORM'] = 'windows'
$launch.Environment['QT_QUICK_BACKEND'] = 'software'
$launch.Environment['CIACCO_QA_STARTUP_TIMING'] = '1'
foreach ($argument in '--smoke', '--no-audio', '--no-sync', '--no-agent-api', '--app-data', $appData) {
    $launch.ArgumentList.Add($argument)
}
Invoke-CheckedProcess $launch 180

$trace = Get-Content -LiteralPath (Join-Path $appData '.qa-startup-timing.log') -Raw
if ($trace -notmatch '(?m)^first_frame (\d+)\r?$') { throw 'Installed app did not report a first frame.' }
$firstFrame = $Matches[1]
Write-Host "Native installer v$version first-frame smoke passed: ${firstFrame}ms"
Write-Host "Commit: $env:GITHUB_SHA"
Write-Host "Installer SHA-256: $((Get-FileHash -LiteralPath $setup -Algorithm SHA256).Hash)"
Write-Host "Installed executable SHA-256: $exeHash"
