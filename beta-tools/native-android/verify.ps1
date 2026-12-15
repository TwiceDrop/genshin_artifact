param([Parameter(Mandatory=$true)][int]$Port, [string]$Sdk = $env:ANDROID_HOME)
$ErrorActionPreference = 'Stop'
if (!$Sdk) { $Sdk = Join-Path $env:USERPROFILE 'AppData/Local/Android/Sdk' }
$adb = Join-Path $Sdk 'platform-tools/adb.exe'
$serial = "emulator-$Port"
$apk = Join-Path $PSScriptRoot '../../.cache/test/native-transport/android/app/build/outputs/apk'
$app = (Resolve-Path -LiteralPath (Join-Path $apk 'debug/app-debug.apk')).Path
$tests = (Resolve-Path -LiteralPath (Join-Path $apk 'androidTest/debug/app-debug-androidTest.apk')).Path
if (& $adb devices | Select-String -Pattern "^$serial\s") { throw "$serial is already in use" }

$emulator = Start-Process -FilePath (Join-Path $Sdk 'emulator/emulator.exe') -WindowStyle Hidden -PassThru `
    -ArgumentList '-avd','MonaOfflineTest','-read-only','-no-snapshot','-no-window','-no-audio','-no-boot-anim','-no-metrics','-port',$Port
$owned = $false
try {
    $deadline = [DateTime]::UtcNow.AddMinutes(3)
    while ([DateTime]::UtcNow -lt $deadline) {
        if (& $adb devices | Select-String -Pattern "^$serial\s+device\b") {
            $name = & $adb -s $serial emu avd name | Select-Object -First 1
            if ($name.Trim() -ne 'MonaOfflineTest') { throw "Wrong AVD at $serial" }
            $owned = $true
            if ((& $adb -s $serial shell getprop sys.boot_completed) -eq '1') { break }
        }
        if ($emulator.HasExited -and $emulator.ExitCode -ne 0) { throw 'Emulator startup failed' }
        Start-Sleep -Milliseconds 500
    }
    if (!$owned -or [DateTime]::UtcNow -ge $deadline) { throw 'Emulator boot timed out' }
    foreach ($package in @('com.mona.artifact.local.debug','com.mona.artifact.local.debug.test')) {
        if (& $adb -s $serial shell pm path $package) { throw "Existing test package $package" }
    }
    foreach ($path in @($app,$tests)) {
        & $adb -s $serial install $path
        if ($LASTEXITCODE -ne 0) { throw "Test install failed $path" }
    }
    & $adb -s $serial shell getprop ro.build.version.sdk
    & $adb -s $serial shell getprop ro.product.cpu.abi
    & $adb -s $serial shell getconf PAGE_SIZE
    & $adb -s $serial shell dumpsys webviewupdate | Select-String -Pattern 'Current WebView package'
    $report = & $adb -s $serial shell am instrument -w -r -e class com.mona.artifact.local.NativeProbeTest com.mona.artifact.local.debug.test/androidx.test.runner.AndroidJUnitRunner
    $report
    if ($LASTEXITCODE -ne 0 -or !($report -match 'OK \(1 test\)')) { throw 'Android WebView probe failed' }
} finally {
    if ($owned) { & $adb -s $serial emu kill }
}
