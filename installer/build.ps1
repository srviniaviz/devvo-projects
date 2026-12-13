# Gera os artefatos de distribuição em dist/:
#   devvo-setup-<versão>.exe   instalador (Inno Setup)
#   devvo-<versão>-x64.zip     cópia portátil
#   SHA256SUMS.txt             hashes conferidos pela auto-atualização
#
# Uso (na raiz do repositório, depois de `cargo build --release`):
#   ./installer/build.ps1 -Version 0.1.0

param(
    [Parameter(Mandatory)] [string] $Version,
    [string] $Exe = "target/release/devvo.exe"
)

$ErrorActionPreference = 'Stop'
Set-Location (Split-Path $PSScriptRoot)

if (-not (Test-Path $Exe)) { throw "não achei $Exe — rode cargo build --release antes" }

$candidates = @(
    "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe",
    "$env:ProgramFiles\Inno Setup 6\ISCC.exe",
    "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe"
)
$iscc = $candidates | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $iscc) {
    Write-Host "Inno Setup não encontrado; instalando pelo Chocolatey..."
    choco install innosetup -y --no-progress | Out-Host
    $iscc = $candidates | Where-Object { Test-Path $_ } | Select-Object -First 1
    if (-not $iscc) { throw "Inno Setup não instalado" }
}

Remove-Item dist -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force dist | Out-Null

& $iscc "/Qp" "/DAppVersion=$Version" "/DSourceExe=$((Resolve-Path $Exe).Path)" installer\devvo.iss
if ($LASTEXITCODE -ne 0) { throw "ISCC falhou ($LASTEXITCODE)" }

Compress-Archive -Force -Path $Exe -DestinationPath "dist/devvo-$Version-x64.zip"

# formato do sha256sum: "<hash>  <arquivo>", com fim de linha LF
$lines = Get-ChildItem dist -File |
    Where-Object Name -ne 'SHA256SUMS.txt' |
    Sort-Object Name |
    ForEach-Object { "{0}  {1}" -f (Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLower(), $_.Name }
[IO.File]::WriteAllText((Join-Path (Resolve-Path dist) 'SHA256SUMS.txt'), ($lines -join "`n") + "`n")

Get-ChildItem dist | Format-Table Name, Length -AutoSize | Out-Host
