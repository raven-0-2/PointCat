param([string]$PackageDirectory = "$PSScriptRoot\..\dist")
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$version = (Get-Content -Raw -LiteralPath "$root\src-tauri\tauri.conf.json" | ConvertFrom-Json).version
if ($version -notmatch '^\d+\.\d+\.\d+$') { throw 'Expected a three-part version.' }
$base = Join-Path (Resolve-Path -LiteralPath $PackageDirectory).Path "PointCat-$version-x64"
$csc = "$env:SystemRoot\Microsoft.NET\Framework64\v4.0.30319\csc.exe"
$metadata = Join-Path $root 'src-tauri\target\setup'
$null = New-Item -ItemType Directory -Force -Path $metadata
'[assembly: System.Reflection.AssemblyVersion("' + $version + '.0")]' |
    Set-Content -LiteralPath "$metadata\version.cs" -Encoding Ascii
& $csc /nologo /target:winexe /platform:x64 /optimize+ /warnaserror+ /reference:System.Windows.Forms.dll `
    "/win32icon:$root\src-tauri\icons\icon.ico" "/resource:$base.msi,PointCat.msi" `
    "/out:$base-setup.exe" "$metadata\version.cs" "$PSScriptRoot\windows-setup.cs"
if ($LASTEXITCODE) { throw 'Could not build the Windows setup executable.' }

# Check the embedded MSI byte for byte without starting the installer.
$setup = [Reflection.Assembly]::Load([IO.File]::ReadAllBytes("$base-setup.exe"))
$stream = $setup.GetManifestResourceStream('PointCat.msi')
try {
    if ((Get-FileHash -InputStream $stream -Algorithm SHA256).Hash -ne
        (Get-FileHash -LiteralPath "$base.msi" -Algorithm SHA256).Hash) {
        throw 'The setup package does not match the MSI.'
    }
} finally { $stream.Dispose() }
Get-FileHash -LiteralPath "$base-setup.exe" -Algorithm SHA256
