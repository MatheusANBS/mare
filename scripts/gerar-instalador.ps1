# Compila o app e o instalador. Resultado em dist\.
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot)
cargo build --release
if ($LASTEXITCODE) { exit $LASTEXITCODE }
cargo build --release -p mare-setup
if ($LASTEXITCODE) { exit $LASTEXITCODE }
$version = (Select-String -Path Cargo.toml -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
New-Item -ItemType Directory -Force dist | Out-Null
Copy-Item target\release\mare-setup.exe "dist\Instalar-Mare-$version.exe" -Force
Get-Item "dist\Instalar-Mare-$version.exe" | Select-Object FullName, Length
