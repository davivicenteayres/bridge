param(
  [int]$Seconds = 60,
  [int]$Settle = 15,
  [double]$MaxMB = 150,
  [double]$MaxCpu = 1,
  [ValidateScript({ $_ -gt 0 -and $_ % 2 -eq 1 })]
  [int]$Samples = 3,
  [int]$Running = 0,
  [string]$Ruler = (Join-Path (Split-Path $PSScriptRoot -Parent) "docs\regua-windows.json"),
  [string]$RulerKey = ""
)
$ErrorActionPreference = "Stop"
. (Join-Path $PSScriptRoot "ruler.ps1")
$root = Split-Path $PSScriptRoot -Parent
$exe = Join-Path $root "tauri\target\release\bridge.exe"
$invariant = [System.Globalization.CultureInfo]::InvariantCulture

function Get-Tree([int]$Top) {
  $all = @(Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId, CreationDate, Name, CommandLine)
  $born = ($all | Where-Object { $_.ProcessId -eq $Top }).CreationDate
  if ($null -eq $born) { throw "o processo $Top não está mais rodando." }
  $family = [System.Collections.Generic.HashSet[int]]::new()
  [void]$family.Add($Top)
  do {
    $grew = $false
    foreach ($process in $all) {
      if ($family.Contains([int]$process.ParentProcessId) -and $process.CreationDate -ge $born -and $family.Add([int]$process.ProcessId)) {
        $grew = $true
      }
    }
  } while ($grew)
  $drawsPage = [bool]($all | Where-Object {
      $family.Contains([int]$_.ProcessId) -and $_.Name -eq "msedgewebview2.exe" -and "$($_.CommandLine)" -like "*--type=renderer*"
    })
  return [pscustomobject]@{ Ids = $family; DrawsPage = $drawsPage }
}

function Get-CpuSeconds($Family) {
  $spent = @{}
  foreach ($process in @(Get-Process -Id @($Family) -ErrorAction SilentlyContinue)) {
    if ($null -ne $process.TotalProcessorTime) { $spent[$process.Id] = $process.TotalProcessorTime.TotalSeconds }
  }
  return $spent
}

function Measure-Tree([int]$Top) {
  $clock = [System.Diagnostics.Stopwatch]::StartNew()
  $atStart = Get-CpuSeconds (Get-Tree $Top).Ids
  $atEnd = @{}
  $memory = [System.Collections.Generic.List[double]]::new()
  $largest = 0
  $drawsPage = $false
  for ($i = 0; $i -lt $Seconds; $i++) {
    Start-Sleep -Seconds 1
    $tree = Get-Tree $Top
    $family = $tree.Ids
    $drawsPage = $drawsPage -or $tree.DrawsPage
    $largest = [Math]::Max($largest, $family.Count)
    $private = 0
    foreach ($counter in @(Get-CimInstance Win32_PerfRawData_PerfProc_Process -Property IDProcess, WorkingSetPrivate)) {
      if ($family.Contains([int]$counter.IDProcess)) { $private += [double]$counter.WorkingSetPrivate }
    }
    $memory.Add($private)
    $now = Get-CpuSeconds $family
    foreach ($id in $now.Keys) { $atEnd[$id] = $now[$id] }
  }
  $wall = $clock.Elapsed.TotalSeconds
  $spent = 0.0
  foreach ($id in $atEnd.Keys) {
    $before = if ($atStart.ContainsKey($id)) { $atStart[$id] } else { 0.0 }
    $spent += [Math]::Max(0.0, $atEnd[$id] - $before)
  }
  return [pscustomobject]@{
    MB        = ($memory | Measure-Object -Average).Average / 1MB
    PeakMB    = ($memory | Measure-Object -Maximum).Maximum / 1MB
    Cpu       = $spent / $wall * 100
    Processes = $largest
    DrawsPage = $drawsPage
  }
}

function Measure-Once([int]$Top) {
  if (-not $env:WEIGH_PROCESS) { return Measure-Tree $Top }
  $words = "$(& $env:WEIGH_PROCESS $Top $Seconds)".Trim() -split '\s+'
  return [pscustomobject]@{
    MB        = [double]::Parse($words[0], $invariant)
    Cpu       = [double]::Parse($words[1], $invariant)
    Processes = [int]$words[2]
    PeakMB    = [double]::Parse($words[3], $invariant)
    DrawsPage = $words[4] -eq "1"
  }
}

$over = $false
function Test-Weight([string]$Label, [int]$Top, [bool]$NeedsPage, [double]$CapMB, [double]$CapCpu) {
  $weights = [System.Collections.Generic.List[object]]::new()
  for ($n = 1; $n -le $Samples; $n++) {
    $weight = Measure-Once $Top
    $weights.Add($weight)
    $mb = $weight.MB.ToString("0.0", $invariant)
    $cpu = $weight.Cpu.ToString("0.00", $invariant)
    $peak = $weight.PeakMB.ToString("0.0", $invariant)
    Write-Output "$Label, medida $n de ${Samples}: $mb MB (pico $peak MB) e $cpu% de CPU de média em $Seconds s, somando $($weight.Processes) processos."
    if ($NeedsPage -and -not $weight.DrawsPage) {
      Write-Output "  a medida $n não achou o msedgewebview2.exe com --type=renderer, o processo que desenha a página: a soma não vale."
      $script:over = $true
    }
  }
  $middle = [int][Math]::Floor($Samples / 2)
  $middleMB = @($weights | ForEach-Object { $_.MB } | Sort-Object)[$middle]
  $middleCpu = @($weights | ForEach-Object { $_.Cpu } | Sort-Object)[$middle]
  $largestPeak = ($weights | Measure-Object -Property PeakMB -Maximum).Maximum
  $processes = ($weights | Measure-Object -Property Processes -Maximum).Maximum
  $mb = $middleMB.ToString("0.0", $invariant)
  $cpu = $middleCpu.ToString("0.00", $invariant)
  $peak = $largestPeak.ToString("0.0", $invariant)
  Write-Output "${Label}: pico de $peak MB, o maior das $Samples medidas, e $cpu% de CPU de média em $Seconds s, a mediana delas ($mb MB de média), somando $processes processos (teto: $(Format-Number $CapMB) MB no pico e $(Format-Number $CapCpu)% de CPU)."
  if ($largestPeak -gt $CapMB) {
    Write-Output (Format-Over "o pico de memória" $largestPeak $CapMB "MB")
    $script:over = $true
  }
  if ($middleCpu -gt $CapCpu) {
    Write-Output (Format-Over "a CPU (a mediana)" $middleCpu $CapCpu "%")
    $script:over = $true
  }
}

function Get-MemoryCap([string]$Sessions) {
  $rule = Read-Ruler $Ruler
  $base = [double]$rule.pesagem.PSObject.Properties[$Sessions].Value.picoMB
  return Get-RulerCap $base ([double]$rule.fator) $MaxMB
}

if ($Running -ne 0) {
  $capMB = if ($RulerKey) { Get-MemoryCap $RulerKey } else { $MaxMB }
  Test-Weight "a Bridge (pid $Running)" $Running $false $capMB $MaxCpu
  if ($over) { exit 1 }
  exit 0
}

if (-not (Test-Path -LiteralPath $exe)) {
  throw "não achei $exe. Monte antes: cd tauri; bun run tauri build --bundles nsis"
}
$rule = Read-Ruler $Ruler
$cap0 = Format-Number (Get-MemoryCap "0")
$cap5 = Format-Number (Get-MemoryCap "5")
Write-Output "a régua (docs/regua-windows.json, medida no main $($rule.sha.Substring(0, 7))): o pico de memória vai até a base ×$(Format-Number ([double]$rule.fator)), ou $MaxMB MB se for menos ($cap0 MB com 0 sessões, $cap5 MB com 5). A CPU fica fora da régua do CI, porque a mediana do mesmo código varia de 0,14% a 0,60% no runner: o teto dela segue $MaxCpu%, e o +25% dela se confere no Windows de verdade (W10)."
foreach ($sessions in 0, 5) {
  $app = Start-Process -FilePath $exe -ArgumentList "--demo", "--demo-sessions", $sessions -PassThru
  try {
    Start-Sleep -Seconds $Settle
    if ($app.HasExited) { throw "a demonstração com $sessions sessões fechou sozinha (saída $($app.ExitCode))." }
    Test-Weight "demonstração com $sessions sessões" $app.Id $true (Get-MemoryCap "$sessions") $MaxCpu
  }
  finally {
    if (-not $app.HasExited) { & taskkill /PID $app.Id /T /F | Out-Null }
  }
}
if ($over) { exit 1 }
