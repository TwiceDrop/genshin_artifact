param([switch]$ReuseNativeSnapshot)

# Keep the exact same kernel source, native CLI and synthetic inputs for
# both desktop and Android while other work continues in the repository.
$ErrorActionPreference = 'Stop'
$repo = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '../..')).Path
$cache = Join-Path $repo '.cache/test/native-transport'
if (!$ReuseNativeSnapshot) {
    foreach ($name in @(
        'kuutar_core/src','kuutar_core/Cargo.toml','kuutar_core/Cargo.lock',
        'kuutar_android/src','kuutar_android/Cargo.toml','kuutar_android/Cargo.lock',
        'kuutar_gpu/src','kuutar_gpu/shaders','kuutar_gpu/Cargo.toml','kuutar_gpu/Cargo.lock'
    )) {
        $destination = Split-Path -Parent (Join-Path $cache $name)
        New-Item -ItemType Directory -Force -Path $destination | Out-Null
        Copy-Item -LiteralPath (Join-Path $repo $name) -Destination $destination -Recurse -Force
    }
}
$web = Join-Path $cache 'dist'
New-Item -ItemType Directory -Path $web -Force | Out-Null
$env:CARGO_TARGET_DIR = Join-Path $cache 'target'
$env:CARGO_INCREMENTAL = '0'
Push-Location -LiteralPath $repo
try {
    & cargo +stable build --release --offline --locked --manifest-path (Join-Path $cache 'kuutar_core/Cargo.toml')
    if ($LASTEXITCODE -ne 0) { throw 'Windows reference build failed' }
    & node beta-tools/native-transport/fixtures.mjs (Join-Path $cache 'target/release/kuutar_core.exe') $web
    if ($LASTEXITCODE -ne 0) { throw 'Fixture preparation failed' }
} finally { Pop-Location }
