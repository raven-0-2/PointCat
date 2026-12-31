param([switch]$Test, [switch]$Release)
$ErrorActionPreference = 'Stop'
$bin = Join-Path $PSScriptRoot 'src-tauri\target\mingw64\bin'
$manifest = Join-Path $PSScriptRoot 'src-tauri\Cargo.toml'
$originalPath = $env:Path
try {
    if (Test-Path "$bin\gcc.exe") { $env:Path = "$bin;$env:Path" }
    if ($Release) {
        cargo build --release --manifest-path $manifest --locked --offline -j 6
    } elseif ($Test) {
        # Cargo can put test executables in a nested build directory. Tauri
        # stages the GNU WebView2 loader at the profile root.
        $loader = "$PSScriptRoot\src-tauri\target\debug\WebView2Loader.dll"
        $artifacts = cargo test --manifest-path $manifest --locked --offline -j 6 --no-run --message-format=json-render-diagnostics
        if ($LASTEXITCODE) { throw "Test compilation failed with code $LASTEXITCODE" }
        foreach ($artifact in ($artifacts | ConvertFrom-Json)) {
            if ($artifact.executable -and $artifact.profile.test -and (Test-Path $loader)) {
                $folder = Split-Path -Parent $artifact.executable
                if ($folder -ne (Split-Path -Parent $loader)) {
                    Copy-Item -LiteralPath $loader -Destination $folder -Force
                }
            }
        }
        cargo test --manifest-path $manifest --locked --offline -j 6
    } else {
        cargo build --manifest-path $manifest --locked --offline -j 6
    }
    if ($LASTEXITCODE) { throw "Cargo exited with code $LASTEXITCODE" }
} finally {
    $env:Path = $originalPath
}
