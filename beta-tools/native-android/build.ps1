param([string]$Sdk = $env:ANDROID_HOME, [switch]$ReuseNativeSnapshot, [switch]$PageProbe)
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../..')).Path
$cache = Join-Path $repo '.cache/test/native-transport'
if (!$Sdk) { $Sdk = Join-Path $env:USERPROFILE 'AppData/Local/Android/Sdk' }
if (!$env:JAVA_HOME) { $env:JAVA_HOME = 'C:\Program Files\Android\Android Studio\jbr' }
$env:VUE_APP_KUUTAR_NATIVE = '1'
$env:ANDROID_HOME = $Sdk
$env:ANDROID_SDK_ROOT = $Sdk
$env:CAPACITOR_DISABLE_TELEMETRY = '1'
$env:CARGO_TARGET_DIR = Join-Path $cache 'target'
$env:CARGO_INCREMENTAL = '0'

function Copy-ProbeInput([string]$Name) {
    $destination = Split-Path -Parent (Join-Path $cache $Name)
    New-Item -ItemType Directory -Force -Path $destination | Out-Null
    Copy-Item -LiteralPath (Join-Path $repo $Name) -Destination $destination -Recurse -Force
}

& (Join-Path $PSScriptRoot '../native-transport/prepare.ps1') -ReuseNativeSnapshot:$ReuseNativeSnapshot
foreach ($name in @(
    'package.json','capacitor.config.json',
    'android/gradle','android/gradle.properties','android/gradlew.bat','android/settings.gradle',
    'android/build.gradle','android/variables.gradle','android/app/build.gradle','android/app/native.gradle',
    'android/app/proguard-rules.pro','android/app/src/main/AndroidManifest.xml',
    'android/app/src/main/res','android/app/src/main/java',
    'node_modules/@capacitor/android/package.json','node_modules/@capacitor/android/capacitor/build.gradle',
    'node_modules/@capacitor/android/capacitor/proguard-rules.pro','node_modules/@capacitor/android/capacitor/src/main'
)) { Copy-ProbeInput $name }

if ($PageProbe) {
    & node (Join-Path $PSScriptRoot '../native-transport/page.mjs')
    if ($LASTEXITCODE -ne 0) { throw 'Isolated site could not be staged' }
    $config = Join-Path $cache 'capacitor.config.json'
    $settings = Get-Content -LiteralPath $config -Raw -Encoding UTF8 | ConvertFrom-Json
    $settings.webDir = 'site'
    [IO.File]::WriteAllText($config, ($settings | ConvertTo-Json -Depth 20), [Text.UTF8Encoding]::new($false))
}

$tests = Join-Path $cache 'android/app/src/androidTest/java/com/mona/artifact/local'
New-Item -ItemType Directory -Path $tests -Force | Out-Null
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'NativeProbeTest.java') -Destination $tests -Force

Push-Location -LiteralPath $cache
try {
    & node (Join-Path $repo 'node_modules/@capacitor/cli/bin/capacitor') sync android
    if ($LASTEXITCODE -ne 0) { throw 'Isolated Capacitor sync failed' }
    & .\android\gradlew.bat -p android --offline --no-daemon --console=plain :app:assembleDebug :app:assembleDebugAndroidTest
    if ($LASTEXITCODE -ne 0) { throw 'Isolated APK build failed' }
    $apk = Join-Path $cache 'android/app/build/outputs/apk/debug/app-debug.apk'
    & (Join-Path $Sdk 'build-tools/36.0.0/zipalign.exe') -c -P 16 4 $apk
    if ($LASTEXITCODE -ne 0) { throw 'APK alignment failed' }
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $archive = [IO.Compression.ZipFile]::OpenRead($apk)
    try {
        foreach ($abi in @('arm64-v8a','x86_64')) {
            $lib = $archive.GetEntry("lib/$abi/libkuutar_android.so")
            if (!$lib) { throw "Missing $abi native library" }
            Write-Output "$($lib.FullName) $($lib.Length)"
        }
        if ($archive.Entries.FullName -match '\.wasm$') { throw 'Unexpected WASM in probe' }
        if ($PageProbe) {
            if (!$archive.GetEntry('assets/public/page-check.js')) { throw 'Missing site probe' }
            Write-Output "Isolated site: $($archive.Entries.Count) APK entries"
        } else {
            $archive.Entries.FullName | Where-Object { $_ -like 'assets/public/*' }
        }
    } finally { $archive.Dispose() }
} finally { Pop-Location }
