# Build the platform-independent WASM and package the plugin manifest at the ZIP root.
$ErrorActionPreference = 'Stop'
Push-Location -LiteralPath $PSScriptRoot
try {
    $output = Join-Path $PSScriptRoot 'dist'
    $archive = Join-Path $output 'nanobug-rust-plugin.zip'
    $files = @(
        (Join-Path $PSScriptRoot 'nanobug-plugin.toml')
        (Join-Path $PSScriptRoot 'detect.js')
        (Join-Path $PSScriptRoot 'target/wasm32-unknown-unknown/release/nanobug_rust_plugin.wasm')
    )
    cargo build --locked --release --target wasm32-unknown-unknown --target-dir (Join-Path $PSScriptRoot 'target')
    if ($LASTEXITCODE -ne 0) { throw 'Rust plugin WASM build failed.' }
    New-Item -ItemType Directory -Path $output -Force | Out-Null
    Compress-Archive -LiteralPath $files -DestinationPath $archive -Force
    Write-Output $archive
} finally {
    Pop-Location
}
