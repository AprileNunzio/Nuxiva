$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

$version = (Select-String -Path "settings\paths.py" -Pattern '^VERSION = "([0-9.]+)"').Matches[0].Groups[1].Value
if (-not $version) { throw "Versione non trovata in settings\paths.py" }
Write-Host "NUXIVA Assistente $version"

python packaging\make_icon.py build\nuxiva.ico
if ($LASTEXITCODE -ne 0) { throw "Generazione dell'icona non riuscita ($LASTEXITCODE)" }
python packaging\make_version.py $version build\version_info.txt
if ($LASTEXITCODE -ne 0) { throw "Generazione delle informazioni di versione non riuscita ($LASTEXITCODE)" }
python -m PyInstaller --noconfirm --clean --distpath build\dist --workpath build\work packaging\nuxiva_assistant.spec
if ($LASTEXITCODE -ne 0) { throw "PyInstaller non riuscito ($LASTEXITCODE)" }
python packaging\verify_bundle.py build\dist\Nuxiva
if ($LASTEXITCODE -ne 0) { throw "Verifica del pacchetto non riuscita ($LASTEXITCODE)" }
$smoke = Start-Process -FilePath "build\dist\Nuxiva\Nuxiva.exe" -ArgumentList "--smoke-test" -PassThru
if (-not $smoke.WaitForExit(90000)) { $smoke.Kill(); throw "Avvio di prova scaduto" }
if ($smoke.ExitCode -ne 0) { throw "Avvio di prova non riuscito ($($smoke.ExitCode))" }

$solarFlags = @()
$cargo = Get-Command cargo.exe -ErrorAction SilentlyContinue
if (-not $cargo) { throw "Rust (cargo) non trovato: Nuxiva Solar fa parte del pacchetto" }
if ($cargo) {
    $solarManifest = Join-Path (Split-Path -Parent (Split-Path -Parent $root)) "solar\Cargo.toml"
    $env:RUSTFLAGS = "-C target-feature=+crt-static"
    cargo build --release --locked -p nuxiva-solar-shell --manifest-path $solarManifest
    if ($LASTEXITCODE -ne 0) { throw "Compilazione di Nuxiva Solar non riuscita ($LASTEXITCODE)" }
    Remove-Item Env:\RUSTFLAGS
    $solarOut = Join-Path (Split-Path -Parent $solarManifest) "target\release\nuxiva-solar.exe"
    New-Item -ItemType Directory -Force -Path build\solar | Out-Null
    Copy-Item $solarOut build\solar\nuxiva-solar.exe -Force
    $solarFlags = @("/DWithSolar=1")
}

$iscc = Get-Command iscc.exe -ErrorAction SilentlyContinue
$compiler = if ($iscc) { $iscc.Source } else { "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe" }
& $compiler "/DAppVersion=$version" @solarFlags packaging\installer.iss
if ($LASTEXITCODE -ne 0) { throw "Inno Setup non riuscito ($LASTEXITCODE)" }

python packaging\sign_manifest.py build\installer\Nuxiva_Setup.exe $version build\installer
if ($LASTEXITCODE -ne 0) { throw "Firma del manifesto non riuscita ($LASTEXITCODE)" }
"version=$version" | Out-File -FilePath build\version.txt -Encoding ascii
