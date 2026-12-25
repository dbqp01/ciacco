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

$work = Join-Path $env:RUNNER_TEMP ('cv5-' + [guid]::NewGuid().ToString('N').Substring(0, 8))
New-Item -ItemType Directory -Path $work | Out-Null
$makensis = & "$PSScriptRoot/get-ci-makensis.ps1" -Destination $work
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
foreach ($path in $installedExe, $uninstaller, $link) {
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { throw "Missing $path" }
}
$exeHash = (Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash
if ((Get-FileHash -LiteralPath $installedExe -Algorithm SHA256).Hash -ne $exeHash) {
    throw 'Installed executable differs from the build.'
}
$version = & python -I -c 'import sys, tomllib; print(tomllib.load(open(sys.argv[1], "rb"))["package"]["version"])' "$PSScriptRoot/../../crates/ciacco-core/Cargo.toml"
if ($LASTEXITCODE -ne 0) { throw 'Could not read the native app version.' }
$registration = Get-ItemProperty -LiteralPath $key
if ($registration.DisplayName -ne 'Ciacco v5' -or $registration.DisplayVersion -ne $version -or
    $registration.UninstallString -ne ('"{0}"' -f $uninstaller)) {
    throw 'Unexpected HKCU uninstall registration.'
}
$shortcut = (New-Object -ComObject WScript.Shell).CreateShortcut($link)
if ($shortcut.TargetPath -ne $installedExe) { throw 'Unexpected Start Menu shortcut target.' }

# Invoke the installed executable's argument parser without creating a window or
# opening the user's profile. Actual D3D11 presentation is a separate local test.
$launch = [Diagnostics.ProcessStartInfo]::new($installedExe)
$launch.UseShellExecute = $false
$launch.RedirectStandardError = $true
$launch.WorkingDirectory = $install
$launch.Environment['PATH'] = Join-Path $env:SystemRoot 'System32'
$launch.ArgumentList.Add('--help')
$process = [Diagnostics.Process]::Start($launch)
try {
    if (-not $process.WaitForExit(30000)) {
        $process.Kill($true)
        throw 'Installed executable loader timed out.'
    }
    $usage = $process.StandardError.ReadToEnd()
    if ($process.ExitCode -ne 1 -or $usage -notmatch '--profile' -or $usage -notmatch '--smoke-ms') {
        throw 'Native executable argument parser failed.'
    }
} finally {
    $process.Dispose()
}
Write-Host "Native installer v$version payload and executable loader verified."
Write-Host "Commit: $env:GITHUB_SHA"
Write-Host "Installer SHA-256: $((Get-FileHash -LiteralPath $setup -Algorithm SHA256).Hash)"
Write-Host "Installed executable SHA-256: $exeHash"
