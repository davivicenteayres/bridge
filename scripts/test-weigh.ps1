$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
$weigh = Join-Path $root "scripts\weigh-tauri.ps1"
$work = Join-Path ([System.IO.Path]::GetTempPath()) "bridge-test-weigh-$PID"
New-Item -ItemType Directory -Path $work -Force | Out-Null
$fake = Join-Path $work "fake.ps1"
Set-Content -LiteralPath $fake -Encoding utf8 -Value @'
$count = Join-Path $env:FAKE_DIR "count"
$n = [int](Get-Content -LiteralPath $count) + 1
Set-Content -LiteralPath $count -Value $n
(Get-Content -LiteralPath (Join-Path $env:FAKE_DIR "weights"))[$n - 1]
'@
$failed = 0
$script:output = ""

function Test-Weigh([string]$Want, [string]$What, [string[]]$Weights, [hashtable]$More = @{}) {
  Set-Content -LiteralPath (Join-Path $work "weights") -Value $Weights
  Set-Content -LiteralPath (Join-Path $work "count") -Value 0
  $env:FAKE_DIR = $work
  $env:WEIGH_PROCESS = $fake
  $global:LASTEXITCODE = 0
  $script:output = (& $weigh -Running $PID -Seconds 1 @More *>&1 | Out-String)
  $got = if ($LASTEXITCODE -eq 0) { "passa" } else { "falha" }
  if ($got -ne $Want) {
    Write-Output "  - a pesagem devia dar '$Want' e deu '$got': $What"
    Write-Output $script:output
    $script:failed++
  }
}

function Test-Shows([string]$What, [string]$Line) {
  if (-not $script:output.Contains($Line)) {
    Write-Output "  - a pesagem devia mostrar '$Line': $What"
    Write-Output $script:output
    $script:failed++
  }
}

try {
  Test-Weigh "passa" "três medidas baixas" @("70.0 0.40 7 71.0 1", "71.0 0.45 7 72.0 1", "72.0 0.50 7 73.0 1")
  Test-Shows "cada medida aparece no log" "medida 1 de 3: 70.0 MB (pico 71.0 MB) e 0.40% de CPU"
  Test-Shows "cada medida aparece no log" "medida 3 de 3: 72.0 MB (pico 73.0 MB) e 0.50% de CPU"
  Test-Shows "a CPU é a mediana e a memória, o pico" "pico de 73.0 MB, o maior das 3 medidas, e 0.45% de CPU de média em 1 s, a mediana delas (71.0 MB de média)"

  Test-Weigh "passa" "uma CPU alta solta não derruba" @("70.0 0.40 7 71.0 1", "70.0 1.50 7 71.0 1", "70.0 0.50 7 71.0 1")
  Test-Shows "a mediana ignora a medida alta solta" "e 0.50% de CPU de média em 1 s, a mediana delas"
  Test-Weigh "falha" "duas CPUs altas derrubam" @("70.0 1.20 7 71.0 1", "70.0 0.40 7 71.0 1", "70.0 1.50 7 71.0 1")
  Test-Shows "a mediana de duas altas passa do teto" "e 1.20% de CPU de média em 1 s, a mediana delas"
  Test-Shows "o teto estourado aparece no log, com quanto passou" "passou do teto: a CPU (a mediana), 1.2%, está 0.2% acima dos 1% (20% a mais)."

  Test-Weigh "falha" "um pico de memória acima do teto derruba, mesmo numa medida só" @("80.0 0.40 7 81.0 1", "140.0 0.40 7 160.0 1", "90.0 0.40 7 91.0 1")
  Test-Shows "o pico é o maior das três" "pico de 160.0 MB, o maior das 3 medidas"
  Test-Weigh "passa" "a memória que cai entre as medidas não esconde o pico, e o pico abaixo do teto passa" @("140.0 0.40 7 149.0 1", "90.0 0.40 7 100.0 1", "50.0 0.40 7 60.0 1")
  Test-Shows "o pico vale, e não a mediana da média" "pico de 149.0 MB, o maior das 3 medidas, e 0.40% de CPU de média em 1 s, a mediana delas (90.0 MB de média)"

  $warm = "70.0 0.90 7 71.0 1"
  $low = @("70.0 0.30 7 71.0 1", "70.0 0.35 7 71.0 1", "70.0 0.40 7 71.0 1")
  Test-Weigh "passa" "no CI, a CPU da bandeja só cai em 1%" (@($warm) + $low) @{ Tray = $true }
  Test-Shows "a medida da bandeja diz que é da bandeja e o teto dela" "na bandeja: pico de 71.0 MB, o maior das 3 medidas, e 0.35% de CPU de média em 1 s, a mediana delas (70.0 MB de média), somando 7 processos (teto: 100 MB no pico e 1% de CPU)"
  Test-Weigh "falha" "no Windows de verdade, com -TrayMaxCpu 0.2, a mesma bandeja cai" (@($warm) + $low) @{ Tray = $true; TrayMaxCpu = 0.2 }
  Test-Weigh "passa" "o teto da bandeja não vale com a janela à vista" $low @{ TrayMaxCpu = 0.2 }
  Test-Weigh "passa" "na bandeja, os números do CI: a primeira medida, alta, é o aquecimento" @("61.0 0.48 7 63.2 1", "53.8 0.02 7 61.2 1", "37.4 0.05 7 38.4 1", "40.0 0.03 7 41.0 1") @{ Tray = $true }
  Test-Shows "o aquecimento aparece no log e diz que não conta" "na bandeja, aquecimento 1 de 1, não conta: 0.48% de CPU"
  Test-Weigh "passa" "na bandeja, o aquecimento não entra na mediana" @($warm, "70.0 0.02 7 71.0 1", $warm, "70.0 0.05 7 71.0 1") @{ Tray = $true; TrayMaxCpu = 0.2 }
  Test-Weigh "falha" "sem aquecimento, a mesma medida alta entra na mediana" @($warm, "70.0 0.02 7 71.0 1", $warm) @{ Tray = $true; TrayWarmup = 0; TrayMaxCpu = 0.2 }
  Test-Weigh "falha" "na bandeja, 110 MB de pico passa dos 100 MB" @($warm, "60.0 0.05 7 62.0 1", "90.0 0.05 7 110.0 1", "54.0 0.02 7 61.0 1") @{ Tray = $true }
  Test-Weigh "passa" "o pico do aquecimento não conta" @("120.0 0.05 7 130.0 1", "60.0 0.05 7 62.0 1", "54.0 0.02 7 61.0 1", "50.0 0.03 7 55.0 1") @{ Tray = $true }
  
  $refused = $false
  try {
    & $weigh -Running $PID -Seconds 1 -Samples 2 *> $null
  }
  catch [System.Management.Automation.ParameterBindingException] {
    # O -Samples par é recusado antes de o script rodar; é isso que este caso confere.
    $refused = $true
  }
  if (-not $refused) {
    Write-Output "  - -Samples par devia ser recusado"
    $failed++
  }
}
finally {
  Remove-Item Env:\WEIGH_PROCESS -ErrorAction SilentlyContinue
  Remove-Item Env:\FAKE_DIR -ErrorAction SilentlyContinue
  Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue
}

if ($failed -gt 0) {
  Write-Output "test-weigh: $failed caso(s) da pesagem não se comportam como deviam: a pesagem mede a Bridge e compara com scripts/regua-windows.json."
  exit 1
}
Write-Output "test-weigh: a CPU vale pela mediana de 3 medidas (uma alta solta não derruba, duas derrubam), a memória pelo pico, e na bandeja vale o teto dela, depois de uma medida de aquecimento que não conta."
exit 0
