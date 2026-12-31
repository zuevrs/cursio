# Set TRANSCRIBE_CPP_DIR to the pinned checkout and pass the directory containing transcribe-cli.exe.
param([string]$OutDir = (Get-Location).Path)
$ErrorActionPreference = 'Stop'
if (-not $env:TRANSCRIBE_CPP_DIR) { throw 'Set TRANSCRIBE_CPP_DIR to a local transcribe.cpp checkout' }
$build = Join-Path ([IO.Path]::GetTempPath()) ([Guid]::NewGuid().ToString())
try {
    & cmake -S $PSScriptRoot -B $build -G 'Visual Studio 17 2022' -A x64 "-DCMAKE_INSTALL_PREFIX=$OutDir"
    if ($LASTEXITCODE) { throw 'Speech configuration failed' }
    & cmake --build $build --target transcribe-resident --config Release --parallel 4
    if ($LASTEXITCODE) { throw 'Speech build failed' }
    & cmake --install $build --config Release
    if ($LASTEXITCODE) { throw 'Speech installation failed' }
    $program = Join-Path $OutDir 'transcribe-resident.exe'
    $digest = (Get-FileHash -LiteralPath $program -Algorithm SHA256).Hash.ToLowerInvariant()
    Write-Output "$digest  $program"
} finally {
    if (Test-Path -LiteralPath $build) { Remove-Item -LiteralPath $build -Recurse -Force }
}
