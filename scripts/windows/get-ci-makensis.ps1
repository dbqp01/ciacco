# Bootstrap the same pinned portable NSIS for both CI packaging paths.
param([Parameter(Mandatory)][string]$Destination)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

# NSIS is not supplied on Windows Server 2025. Pin the portable distribution.
# https://sourceforge.net/projects/nsis/files/NSIS%203/3.13/nsis-3.13.zip/download
$nsisHash = 'ba63dffc4410ee89193e1cb5a41989991bd77c61068da17e3156d136b7b0b3d8'
New-Item -ItemType Directory -Path $Destination -Force | Out-Null
$zip = Join-Path $Destination 'nsis-3.13.zip'
curl.exe --fail --location --silent --show-error --retry 2 --retry-max-time 90 --connect-timeout 15 --max-time 90 --output $zip 'https://downloads.sourceforge.net/project/nsis/NSIS%203/3.13/nsis-3.13.zip'
if ($LASTEXITCODE -ne 0) { throw 'Could not download portable NSIS.' }
if ((Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash -ne $nsisHash) {
    throw 'Portable NSIS SHA-256 mismatch.'
}
Expand-Archive -LiteralPath $zip -DestinationPath $Destination

$makensis = Join-Path $Destination 'nsis-3.13/makensis.exe'
if (-not (Test-Path -LiteralPath $makensis -PathType Leaf)) {
    throw 'Portable NSIS did not contain makensis.exe.'
}
(Resolve-Path -LiteralPath $makensis).Path
