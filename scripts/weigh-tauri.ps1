param(
  [int]$Seconds = 60,
  [int]$Settle = 15,
  [double]$MaxMB = 150,
  [double]$MaxCpu = 1,
  [int]$Running = 0
)
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
$exe = Join-Path $root "tauri\target\release\bridge.exe"
$invariant = [System.Globalization.CultureInfo]::InvariantCulture

function Get-Tree([int]$Top) {
  $all = @(Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId, CreationDate)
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
  return , $family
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
  $atStart = Get-CpuSeconds (Get-Tree $Top)
  $atEnd = @{}
  $memory = [System.Collections.Generic.List[double]]::new()
  $largest = 0
  for ($i = 0; $i -lt $Seconds; $i++) {
    Start-Sleep -Seconds 1
    $family = Get-Tree $Top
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
    Cpu       = $spent / $wall * 100
    Processes = $largest
  }
}

$over = $false
function Test-Weight([string]$Label, $Weight) {
  $mb = $Weight.MB.ToString("0.0", $invariant)
  $cpu = $Weight.Cpu.ToString("0.00", $invariant)
  Write-Output "${Label}: $mb MB e $cpu% de CPU de média em $Seconds s, somando $($Weight.Processes) processos (teto: $MaxMB MB e $MaxCpu%)."
  if ($Weight.MB -gt $MaxMB -or $Weight.Cpu -gt $MaxCpu) {
    Write-Output "  passou do teto."
    $script:over = $true
  }
}

if ($Running -ne 0) {
  Test-Weight "a Bridge (pid $Running)" (Measure-Tree $Running)
  if ($over) { exit 1 }
  exit 0
}

if (-not (Test-Path -LiteralPath $exe)) {
  throw "não achei $exe. Monte antes: cd tauri; bun run tauri build --bundles nsis"
}
foreach ($sessions in 0, 5) {
  $app = Start-Process -FilePath $exe -ArgumentList "--demo", "--demo-sessions", $sessions -PassThru
  try {
    Start-Sleep -Seconds $Settle
    if ($app.HasExited) { throw "a demonstração com $sessions sessões fechou sozinha (saída $($app.ExitCode))." }
    $weight = Measure-Tree $app.Id
    Test-Weight "demonstração com $sessions sessões" $weight
    if ($weight.Processes -lt 2) {
      Write-Output "  a medida achou só o processo do app, sem os do WebView2: a soma não vale."
      $over = $true
    }
  }
  finally {
    if (-not $app.HasExited) { & taskkill /PID $app.Id /T /F | Out-Null }
  }
}
if ($over) { exit 1 }
