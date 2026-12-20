param(
    [string]$TargetDir = "$env:LOCALAPPDATA\OpenBill\android-target"
)
$ErrorActionPreference = "Stop"

$repo = Split-Path -Parent $PSScriptRoot
$sdk = if ($env:ANDROID_HOME) { $env:ANDROID_HOME } else { "$env:LOCALAPPDATA\Android\Sdk" }
$ndk = "$sdk\ndk\29.0.14206865"
if (-not (Test-Path $ndk)) { throw "NDK 29.0.14206865 not found in $sdk\ndk" }
if ($TargetDir -match ' ') { throw "TargetDir must not contain spaces: $TargetDir" }
if (-not $env:CARGO_APK_RELEASE_KEYSTORE -or -not $env:CARGO_APK_RELEASE_KEYSTORE_PASSWORD) {
    throw "Set CARGO_APK_RELEASE_KEYSTORE and CARGO_APK_RELEASE_KEYSTORE_PASSWORD first."
}

$env:ANDROID_NDK_HOME = $ndk
$env:NDK_HOME = $ndk
$env:CARGO_TARGET_DIR = $TargetDir

$env:CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER = "$PSScriptRoot\launcher\android\ndk-link.cmd"

Push-Location "$PSScriptRoot\launcher"
try {
    dx bundle --android --release --target aarch64-linux-android -p OpenBill-mobile
    if ($LASTEXITCODE -ne 0) { throw "dx bundle failed" }
} finally { Pop-Location }

$project = "$TargetDir\dx\OpenBill-mobile\release\android\app"
Push-Location $project
try {
    & .\gradlew.bat assembleRelease -q
    if ($LASTEXITCODE -ne 0) { throw "gradle assembleRelease failed" }
} finally { Pop-Location }

$tools = Get-ChildItem "$sdk\build-tools" -Directory | Sort-Object { [version]($_.Name -replace '[^0-9.].*$', '') } | Select-Object -Last 1
$out = "$repo\target\android"
New-Item -ItemType Directory -Force $out | Out-Null
$aligned = "$out\OpenBill-aligned.apk"
& "$($tools.FullName)\zipalign.exe" -f -p 4 "$project\app\build\outputs\apk\release\app-release-unsigned.apk" $aligned
if ($LASTEXITCODE -ne 0) { throw "zipalign failed" }
& "$($tools.FullName)\apksigner.bat" sign --ks $env:CARGO_APK_RELEASE_KEYSTORE --ks-pass env:CARGO_APK_RELEASE_KEYSTORE_PASSWORD --out "$out\OpenBill.apk" $aligned
if ($LASTEXITCODE -ne 0) { throw "apksigner failed" }
Remove-Item $aligned, "$out\OpenBill.apk.idsig" -ErrorAction SilentlyContinue

$size = (Get-Item "$out\OpenBill.apk").Length
Write-Host ("Built {0} ({1:N1} MB). Install: adb install -r `"{0}`"" -f "$out\OpenBill.apk", ($size / 1MB))
