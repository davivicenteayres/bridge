$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
$weigh = Join-Path $root "scripts\weigh-tauri.ps1"
$size = Join-Path $root "scripts\size-tauri.ps1"
. (Join-Path $root "scripts\ruler.ps1")
$work = Join-Path ([System.IO.Path]::GetTempPath()) "bridge-test-ruler-$PID"
New-Item -ItemType Directory -Path $work -Force | Out-Null
$failed = 0
$script:output = ""

function Write-Ruler([string]$Name, [string]$InstalledBase = "4000", [string]$TrayBase = "60") {
  $path = Join-Path $work $Name
  Set-Content -LiteralPath $path -Encoding utf8 -Value @"
{
  "sha": "0123456789abcdef0123456789abcdef01234567",
  "fator": 1.25,
  "pesagem": { "0": { "picoMB": 70 }, "5": { "picoMB": 80 }, "bandeja": { "picoMB": $TrayBase }, "anfitriao": { "picoMB": 5 }, "anfitriaoSemServidor": { "picoMB": 3 } },
  "tamanho": { "instaladorBytes": 1000, "pastaInstaladaBytes": $InstalledBase }
}
"@
  return $path
}

function Test-Run([string]$Want, [string]$What, [scriptblock]$Run) {
  $global:LASTEXITCODE = 0
  $script:output = (& $Run *>&1 | Out-String)
  $got = if ($LASTEXITCODE -eq 0) { "passa" } else { "falha" }
  if ($got -ne $Want) {
    Write-Output "  - devia dar '$Want' e deu '$got': $What"
    Write-Output $script:output
    $script:failed++
  }
}

function Test-Shows([string]$What, [string]$Line) {
  if (-not $script:output.Contains($Line)) {
    Write-Output "  - devia mostrar '$Line': $What"
    Write-Output $script:output
    $script:failed++
  }
}

function New-Bytes([string]$Path, [int]$Count) {
  New-Item -ItemType Directory -Path (Split-Path $Path -Parent) -Force | Out-Null
  [System.IO.File]::WriteAllBytes($Path, [byte[]]::new($Count))
}

try {
  $ruler = Write-Ruler "regua.json"
  $nullRuler = Write-Ruler "sem-base.json" "null"
  $noTray = Write-Ruler "sem-bandeja.json" "4000" "null"

  $real = Read-Ruler (Join-Path $root "scripts\regua-windows.json")
  if ([double]$real.fator -ne 1.25) {
    Write-Output "  - a régua do repo devia ter o fator 1.25 do pedido (+25%), e tem $($real.fator)"
    $failed++
  }
  if ((Get-RulerCap 82 1.25 150) -ne 102.5) { Write-Output "  - o teto devia ser a base ×1,25"; $failed++ }
  if ((Get-RulerCap 130 1.25 150) -ne 150) { Write-Output "  - o teto devia ficar no atual quando ele é menor"; $failed++ }
  $refused = $false
  try { Read-Ruler $noTray | Out-Null } catch { $refused = $true }
  if (-not $refused) { Write-Output "  - sem a base da bandeja, a régua devia ser recusada"; $failed++ }

  New-Bytes (Join-Path $work "ok\Bridge_setup.exe") 1200
  New-Bytes (Join-Path $work "ok\installed\bridge.exe") 3000
  New-Bytes (Join-Path $work "ok\installed\resources\a.bin") 1900
  Test-Run "passa" "instalador e pasta abaixo do teto" { & $size -Installer (Join-Path $work "ok\Bridge_setup.exe") -Installed (Join-Path $work "ok\installed") -Ruler $ruler }
  Test-Shows "o tamanho aparece com o teto e a base" "o instalador: 1200 bytes (0.00 MiB), teto de 1250 bytes (a base 1000 ×1.25)."
  Test-Shows "a pasta soma os arquivos de dentro" "a pasta instalada: 4900 bytes"

  New-Bytes (Join-Path $work "big\Bridge_setup.exe") 1300
  Test-Run "falha" "instalador acima do teto" { & $size -Installer (Join-Path $work "big\Bridge_setup.exe") -Installed (Join-Path $work "ok\installed") -Ruler $ruler }
  Test-Shows "diz qual passou e por quanto" "passou do teto: o instalador, 1300 bytes, está 50 bytes acima dos 1250 bytes (4% a mais)."

  New-Bytes (Join-Path $work "ok\installed\resources\b.bin") 200
  Test-Run "falha" "pasta instalada acima do teto" { & $size -Installer (Join-Path $work "ok\Bridge_setup.exe") -Installed (Join-Path $work "ok\installed") -Ruler $ruler }
  Test-Shows "diz qual passou e por quanto" "passou do teto: a pasta instalada, 5100 bytes, está 100 bytes acima dos 5000 bytes (2% a mais)."

  Test-Run "falha" "sem a base de um tamanho, a régua não deixa passar" { & $size -Installer (Join-Path $work "ok\Bridge_setup.exe") -Installed (Join-Path $work "ok\installed") -Ruler $nullRuler }
  Test-Shows "pede a base e diz o número medido" "a pasta instalada: 5100 bytes (0.00 MiB), e a régua não tem a base dele."

  $fake = Join-Path $work "fake.ps1"
  Set-Content -LiteralPath $fake -Encoding utf8 -Value @'
$count = Join-Path $env:FAKE_DIR "count"
$n = [int](Get-Content -LiteralPath $count) + 1
Set-Content -LiteralPath $count -Value $n
(Get-Content -LiteralPath (Join-Path $env:FAKE_DIR "weights"))[$n - 1]
'@
  $env:FAKE_DIR = $work
  $env:WEIGH_PROCESS = $fake
  function Test-Weigh([string]$Want, [string]$What, [string[]]$Weights, [string]$Key, [hashtable]$Extra = @{}) {
    Set-Content -LiteralPath (Join-Path $work "weights") -Value $Weights
    Set-Content -LiteralPath (Join-Path $work "count") -Value 0
    Test-Run $Want $What { & $weigh -Running $PID -Seconds 1 -Ruler $ruler -RulerKey $Key @Extra }
  }
  Test-Weigh "passa" "memória até a base ×1,25 passa" @("70.0 0.40 7 99.0 1", "70.0 0.40 7 100.0 1", "70.0 0.40 7 98.0 1") "5"
  Test-Shows "o teto da régua aparece no log" "(teto: 100 MB no pico e 1% de CPU)"
  Test-Weigh "falha" "memória acima da base ×1,25 cai" @("70.0 0.40 7 99.0 1", "70.0 0.40 7 103.0 1", "70.0 0.40 7 98.0 1") "5"
  Test-Shows "diz qual passou e por quanto" "passou do teto: o pico de memória, 103 MB, está 3 MB acima dos 100 MB (3% a mais)."
  Test-Weigh "falha" "cada demonstração tem a base dela" @("70.0 0.40 7 88.0 1", "70.0 0.40 7 89.0 1", "70.0 0.40 7 90.0 1") "0"
  Test-Shows "a base de 0 agentes é outra" "está 2.5 MB acima dos 87.5 MB"
  Test-Weigh "passa" "a CPU não entra na régua: 0,9% passa, abaixo do teto de 1%" @("70.0 0.90 7 71.0 1", "70.0 0.90 7 71.0 1", "70.0 0.90 7 71.0 1") "5"
  $warm = "70.0 0.40 7 90.0 1"
  Test-Weigh "passa" "na bandeja, até a base dela ×1,25 passa" @($warm, "50.0 0.05 7 74.0 1", "50.0 0.05 7 75.0 1", "50.0 0.05 7 60.0 1") "bandeja" @{ Tray = $true }
  Test-Shows "o teto da bandeja vem da régua" "na bandeja: pico de 75.0 MB, o maior das 3 medidas, e 0.05% de CPU de média em 1 s, a mediana delas (50.0 MB de média), somando 7 processos (teto: 75 MB no pico e 1% de CPU)."
  Test-Weigh "falha" "na bandeja, acima da base dela ×1,25 cai" @($warm, "50.0 0.05 7 74.0 1", "50.0 0.05 7 78.0 1", "50.0 0.05 7 60.0 1") "bandeja" @{ Tray = $true }
  Test-Shows "diz qual passou e por quanto" "passou do teto: o pico de memória, 78 MB, está 3 MB acima dos 75 MB (4% a mais)."
  Test-Weigh "falha" "na bandeja, os 100 MB seguram se forem menores que a base ×1,25" @($warm, "50.0 0.05 7 74.0 1", "50.0 0.05 7 75.0 1", "50.0 0.05 7 60.0 1") "bandeja" @{ Tray = $true; TrayMaxMB = 70 }
  Test-Shows "o teto menor aparece no log" "(teto: 70 MB no pico e 1% de CPU)"
}
finally {
  Remove-Item Env:\WEIGH_PROCESS -ErrorAction SilentlyContinue
  Remove-Item Env:\FAKE_DIR -ErrorAction SilentlyContinue
  Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue
}

if ($failed -gt 0) {
  Write-Output "test-ruler: $failed caso(s) da régua não se comportam como deviam: a memória e o tamanho ficam dentro de scripts/regua-windows.json."
  exit 1
}
Write-Output "test-ruler: a memória e o tamanho vão até a base ×1,25 da régua (ou o teto atual, se for menor), na bandeja também, quem passa diz qual e por quanto, sem base não passa, e a CPU fica fora da régua."
exit 0
