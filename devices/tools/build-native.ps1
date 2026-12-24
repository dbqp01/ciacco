# Build libciacco_android_ffi.so for every Android ABI packaged by the app.
$ErrorActionPreference = "Stop"

$Root = Resolve-Path (Join-Path $PSScriptRoot "../..")
Set-Location $Root

if (-not $env:ANDROID_NDK_HOME) {
    $Sdk = if ($env:ANDROID_SDK_ROOT) { $env:ANDROID_SDK_ROOT } else { $env:ANDROID_HOME }
    if (-not $Sdk) { throw "Set ANDROID_NDK_HOME or ANDROID_SDK_ROOT." }
    $env:ANDROID_NDK_HOME = Get-ChildItem (Join-Path $Sdk "ndk") -Directory |
        Sort-Object { [version]($_.Name -replace '-.*$', '') } |
        Select-Object -Last 1 -ExpandProperty FullName
}

$CargoProfile = if ($args.Count -gt 0) { $args[0] } else { "--release" }
if ($CargoProfile -notin @("--release", "--debug")) {
    throw "Usage: build-native.ps1 [--release|--debug]"
}

# NDK r28+ links 16 KB-aligned by default; keep it explicit for newer devices.
$PageFlag = "-C link-arg=-Wl,-z,max-page-size=16384"
if (-not $env:CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS) {
    $env:CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS = $PageFlag
}
if (-not $env:CARGO_TARGET_X86_64_LINUX_ANDROID_RUSTFLAGS) {
    $env:CARGO_TARGET_X86_64_LINUX_ANDROID_RUSTFLAGS = $PageFlag
}

cargo ndk -t arm64-v8a -t x86_64 -P 26 --link-libcxx-shared `
    -o devices/app/src/main/jniLibs build --locked -p android-ffi $CargoProfile
if ($LASTEXITCODE -ne 0) { throw "cargo ndk failed." }

foreach ($Abi in @("arm64-v8a", "x86_64")) {
    $Lib = "devices/app/src/main/jniLibs/$Abi/libciacco_android_ffi.so"
    if (-not (Test-Path $Lib)) { throw "Missing $Lib" }
    Write-Host "Built $Lib"
}
