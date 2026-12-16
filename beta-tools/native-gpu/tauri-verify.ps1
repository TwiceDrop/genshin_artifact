param([int]$Adapter, [switch]$WebView, [switch]$ReuseNativeSnapshot, [switch]$PageProbe)

# Compile the actual command and ACL files against an empty tar payload.
# The WebView probe uses a hidden test host and a private profile. Neither
# mode starts the production shell, its local server or reads app data.
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../..')).Path
$cache = Join-Path $repo '.cache/test/native-tauri'
if ($PageProbe) { $WebView = $true }
if ($WebView) {
    if (!$PSBoundParameters.ContainsKey('Adapter')) { throw 'Specify a hardware adapter with -Adapter' }
    & (Join-Path $PSScriptRoot '../native-transport/prepare.ps1') -ReuseNativeSnapshot:$ReuseNativeSnapshot
    $cache = Join-Path $repo '.cache/test/native-transport'
}
$copy = Join-Path $cache 'tauri-exe'
foreach ($name in @('tauri-exe','public','docs/specs/native-rust-kernel/baseline','kuutar_core/examples')) {
    New-Item -ItemType Directory -Force -Path (Join-Path $cache $name) | Out-Null
}
foreach ($name in @('src','bootstrap','capabilities','permissions','Cargo.lock','tauri.conf.json','build.rs')) {
    Copy-Item -LiteralPath (Join-Path $repo "tauri-exe/$name") -Destination $copy -Recurse -Force
}
foreach ($name in @('package.json','public/favicon.ico','docs/specs/native-rust-kernel/baseline/team-lunar-input.json','docs/specs/native-rust-kernel/baseline/single.json','kuutar_core/examples/rotation.json')) {
    Copy-Item -LiteralPath (Join-Path $repo $name) -Destination (Join-Path $cache $name) -Force
}
$manifest = Get-Content -Raw -Encoding UTF8 -LiteralPath (Join-Path $repo 'tauri-exe/Cargo.toml')
if (!$WebView) {
    $manifest = $manifest.Replace('../kuutar_', $repo.Replace([IO.Path]::DirectorySeparatorChar,'/') + '/kuutar_')
}
[IO.File]::WriteAllText((Join-Path $copy 'Cargo.toml'), $manifest, [Text.UTF8Encoding]::new($false))
$file = [IO.File]::Create((Join-Path $copy 'payload.tar.gz'))
try {
    $gzip = [IO.Compression.GZipStream]::new($file,[IO.Compression.CompressionMode]::Compress)
    try { $gzip.Write([byte[]]::new(1024),0,1024) } finally { $gzip.Dispose() }
} finally { $file.Dispose() }
$env:CARGO_TARGET_DIR = Join-Path $cache 'target'
$env:CARGO_INCREMENTAL = '0'
$env:CARGO_PROFILE_TEST_DEBUG = '0'
if ($WebView) {
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'webview.rs') -Destination (Join-Path $copy 'src/main.rs') -Force
    & cargo +stable build --release --offline --locked --manifest-path (Join-Path $copy 'Cargo.toml')
    if ($LASTEXITCODE -ne 0) { throw 'WebView2 probe failed to build' }
    if ($PageProbe) {
        & node (Join-Path $PSScriptRoot '../native-transport/page.mjs')
        if ($LASTEXITCODE -ne 0) { throw 'Isolated site could not be staged' }
        & node (Join-Path $PSScriptRoot 'webview.mjs') $Adapter --page
    } else {
        & node (Join-Path $PSScriptRoot 'webview.mjs') $Adapter
    }
    if ($LASTEXITCODE -ne 0) { throw 'WebView2 probe failed' }
    return
}
$cargoArgs = @('+stable','test','--offline','--locked','--manifest-path',(Join-Path $copy 'Cargo.toml'))
if ($PSBoundParameters.ContainsKey('Adapter')) {
    $env:KUUTAR_GPU_ADAPTER = "$Adapter"
    $cargoArgs += @('--','--include-ignored')
}
& cargo @cargoArgs
if ($LASTEXITCODE -ne 0) { throw "Native IPC verification failed ($LASTEXITCODE)" }
