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

function Test-Weigh([string]$Want, [string]$What, [string[]]$Weights) {
  Set-Content -LiteralPath (Join-Path $work "weights") -Value $Weights
  Set-Content -LiteralPath (Join-Path $work "count") -Value 0
  $env:FAKE_DIR = $work
  $env:WEIGH_PROCESS = $fake
  $global:LASTEXITCODE = 0
  $script:output = (& $weigh -Running $PID -Seconds 1 *>&1 | Out-String)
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
  Write-Output "test-weigh: $failed caso(s) da pesagem não se comportam como o docs/codigo.md diz."
  exit 1
}
Write-Output "test-weigh: a CPU vale pela mediana de 3 medidas (uma alta solta não derruba, duas derrubam) e a memória pelo pico."
exit 0
