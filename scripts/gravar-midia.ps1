# Regrava as imagens de docs\midia. Precisa do ffmpeg com libwebp no PATH.
# Tudo acontece numa pasta temporaria, com dados de exemplo: nada e limpo nem
# instalado de verdade.
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$media = Join-Path $root 'docs\midia'
$work = Join-Path $root 'target\midia'
$box = Join-Path $work ("ensaio-" + [guid]::NewGuid().ToString('N').Substring(0, 8))
Set-Location $root
New-Item -ItemType Directory -Force $media, $box | Out-Null

function Assert-Ok($what) { if ($LASTEXITCODE) { throw "$what falhou ($LASTEXITCODE)" } }

cargo build --release
Assert-Ok 'compilar o app'
$env:CARGO_TARGET_DIR = $work
cargo build --release --features tour
Assert-Ok 'compilar o app para gravacao'
cargo build --release -p mare-setup --features tour
Assert-Ok 'compilar o instalador para gravacao'
$env:CARGO_TARGET_DIR = $null

$env:MARE_SETUP_SANDBOX = $box
function Record($name, $program, $arguments) {
    $env:MARE_DATA_DIR = Join-Path $box "dados-$name"
    $env:MARE_RECORD = Join-Path $box "$name.mkv"
    $options = @{ FilePath = Join-Path $work "release\$program"; PassThru = $true }
    if ($arguments) { $options.ArgumentList = $arguments }
    $process = Start-Process @options
    $null = $process.Handle
    $process
}
# O instalador termina antes, porque a remocao parte do que ele criou.
$app = Record 'app' 'mare.exe'
$install = Record 'instalar' 'mare-setup.exe'
$install.WaitForExit()
$remove = Record 'remover' 'mare.exe' '--uninstall-now'
$remove.WaitForExit()
$app.WaitForExit()
$env:MARE_RECORD = $env:MARE_DATA_DIR = $env:MARE_SETUP_SANDBOX = $null

function Animate($source, $target, $from, $to, $width) {
    ffmpeg -y -loglevel error -i "$box\$source.mkv" -vf "trim=${from}:${to},setpts=PTS-STARTPTS,fps=20,scale=${width}:-2:flags=lanczos" `
        -c:v libwebp_anim -lossless 0 -quality 70 -compression_level 4 -loop 0 "$media\$target.webp"
    Assert-Ok $target
}
function Still($source, $target, $at) {
    ffmpeg -y -loglevel error -ss $at -i "$box\$source.mkv" -frames:v 1 -c:v libwebp -quality 90 "$media\$target.webp"
    Assert-Ok $target
}
Animate 'app' 'limpeza' 0 9 960
Animate 'app' 'telas' 9 31 960
Animate 'instalar' 'instalador' 0 9.3 860
Still 'app' 'inicio' 2.4
Still 'app' 'limpando' 4.2
Still 'app' 'resultado' 8.2
Still 'app' 'processos' 16.8
Still 'app' 'automatico' 21.9
Still 'app' 'historico' 25
Still 'app' 'ajustes' 28
Still 'remover' 'remover' 2.4

Remove-Item -Recurse -Force $box
Get-ChildItem $media | Select-Object Name, @{ n = 'KB'; e = { [math]::Round($_.Length / 1KB) } }
