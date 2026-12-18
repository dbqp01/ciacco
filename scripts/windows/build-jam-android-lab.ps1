param(
    [string]$Jdk = 'C:\Android\jdk21',
    [string]$Sdk = 'C:\Android\sdk'
)
$ErrorActionPreference='Stop'
$repo=(Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..\..')).Path
$drive=(Split-Path -Qualifier $repo).TrimEnd(':')
if ([long](Get-PSDrive -Name $drive).Free -lt (3.5GB+128MB)) {
    throw 'Not enough headroom for the independent Android lab build'
}
$buildTools=Join-Path $Sdk 'build-tools\36.0.0'
$jar=Join-Path $Sdk 'platforms\android-35\android.jar'
$src=Join-Path $repo 'devices\tools\jam-lab'
$tools=@(Join-Path $Jdk 'bin\javac.exe'; Join-Path $Jdk 'bin\jar.exe'; Join-Path $Jdk 'bin\keytool.exe';
         Join-Path $buildTools 'aapt2.exe'; Join-Path $buildTools 'd8.bat'; Join-Path $buildTools 'zipalign.exe';
         Join-Path $buildTools 'apksigner.bat'; $jar)
foreach($tool in $tools) { if (!(Test-Path -LiteralPath $tool -PathType Leaf)) { throw "Missing installed tool: $tool" } }
$env:JAVA_HOME=(Resolve-Path -LiteralPath $Jdk).Path
$nonce=[Guid]::NewGuid().ToString('N')
$qa=Join-Path $env:TEMP "ciacco-android-jam-build-$nonce"
$target=Join-Path $repo "target\jam-android-qa-$($nonce.Substring(0,8))"
$null=New-Item -ItemType Directory "$qa\classes","$qa\dex",$target
function Run($binary,[object[]]$parameters) {
    & $binary @parameters
    if ($LASTEXITCODE -ne 0) {throw "Local build tool failed: $binary ($LASTEXITCODE)"}
}
try {
    Run $tools[0] @('-encoding','UTF-8','--release','11','-classpath',$jar,'-d',"$qa\classes",
                    "$src\JamPinnedGuest.java","$src\JamLabActivity.java")
    $classes=@(Get-ChildItem -LiteralPath "$qa\classes" -Filter '*.class' -File -Recurse | ForEach-Object FullName)
    if (!$classes) {throw 'No Java classes were produced'}
    Run $tools[4] (@('--release', '--min-api', '29', '--lib', $jar, '--output', "$qa\dex") + $classes)
    Run $tools[3] @('link','-I',$jar,'--manifest',"$src\AndroidManifest.xml",'-o',"$qa\base.apk")
    Run $tools[1] @('uf',"$qa\base.apk",'-C',"$qa\dex",'classes.dex')
    Run $tools[5] @('-f','4',"$qa\base.apk","$qa\aligned.apk")
    $keystore=Join-Path $qa 'temporary-debug.p12'
    # Build-local throwaway test key, never any user or release signing key.
    Run $tools[2] @('-genkeypair','-storetype','PKCS12','-keystore',$keystore,
       '-alias','ciacco-jam-qa','-storepass','changeit','-keypass','changeit','-dname','CN=Ciacco Local Jam QA',
       '-keyalg','EC','-groupname','secp256r1','-validity','10','-noprompt')
    $apk=Join-Path $target 'Ciacco-Jam-local-lab.apk'
    Run $tools[6] @('sign','--ks',$keystore,'--ks-key-alias','ciacco-jam-qa','--ks-pass','pass:changeit',
         '--key-pass','pass:changeit','--out',$apk,"$qa\aligned.apk")
    Run $tools[6] @('verify','--verbose','--print-certs',$apk)
    Run $tools[3] @('dump','badging',$apk)
    Get-FileHash -LiteralPath $apk | Select-Object Path,Hash
} finally {
    if (Test-Path -LiteralPath $qa) {
        $resolved=(Resolve-Path -LiteralPath $qa).Path
        $root=(Resolve-Path -LiteralPath $env:TEMP).Path
        $links=Get-ChildItem -LiteralPath $resolved -Recurse -Force | Where-Object {($_.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0}
        if ((Split-Path -Parent $resolved) -ne $root -or (Split-Path -Leaf $resolved) -ne "ciacco-android-jam-build-$nonce" -or $links){
            throw 'Refusing unexpected directory cleanup'
        }
        Remove-Item -LiteralPath $resolved -Recurse -Force
    }
}
