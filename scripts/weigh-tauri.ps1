param(
  [int]$Seconds = 60,
  [int]$Settle = 15,
  [double]$MaxMB = 150,
  [double]$MaxCpu = 1,
  [ValidateScript({ $_ -gt 0 -and $_ % 2 -eq 1 })]
  [int]$Samples = 3,
  [int]$Running = 0,
  [double]$TrayMaxMB = 100,
  [double]$TrayMaxCpu = 1,
  [ValidateRange(0, 3)]
  [int]$TrayWarmup = 1,
  [switch]$Tray,
  [ValidateSet("mica", "acrylic")]
  [string[]]$Glass = @(),
  [ValidateSet(30, 60)]
  [int[]]$FirstOpen = @(),
  [ValidateSet("0", "5", "bandeja", "tunel")]
  [string[]]$Only = @("0", "5", "bandeja"),
  [string]$Ruler = (Join-Path (Split-Path $PSScriptRoot -Parent) "scripts\regua-windows.json"),
  [string]$RulerKey = ""
)
$ErrorActionPreference = "Stop"
. (Join-Path $PSScriptRoot "ruler.ps1")
. (Join-Path $PSScriptRoot "glass-line.ps1")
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
  $labels = @{}
  foreach ($process in $all) {
    if ($family.Contains([int]$process.ProcessId)) {
      $kind = if ("$($process.CommandLine)" -match '--type=([a-z-]+)') { " ($($Matches[1]))" } else { "" }
      $labels[[int]$process.ProcessId] = "$($process.Name)$kind"
    }
  }
  return [pscustomobject]@{ Ids = $family; DrawsPage = $drawsPage; Labels = $labels }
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
  $labels = @{}
  $most = 0
  $byProcess = @{}
  for ($i = 0; $i -lt $Seconds; $i++) {
    Start-Sleep -Seconds 1
    $tree = Get-Tree $Top
    $family = $tree.Ids
    $drawsPage = $drawsPage -or $tree.DrawsPage
    foreach ($id in $tree.Labels.Keys) { $labels[$id] = $tree.Labels[$id] }
    $largest = [Math]::Max($largest, $family.Count)
    $private = 0
    $parts = @{}
    foreach ($counter in @(Get-CimInstance Win32_PerfRawData_PerfProc_Process -Property IDProcess, WorkingSetPrivate)) {
      if ($family.Contains([int]$counter.IDProcess)) {
        $private += [double]$counter.WorkingSetPrivate
        $label = $labels[[int]$counter.IDProcess]
        $parts[$label] = $(if ($parts.ContainsKey($label)) { $parts[$label] } else { 0.0 }) + [double]$counter.WorkingSetPrivate
      }
    }
    $memory.Add($private)
    if ($private -gt $most) { $most = $private; $byProcess = $parts }
    $now = Get-CpuSeconds $family
    foreach ($id in $now.Keys) { $atEnd[$id] = $now[$id] }
  }
  $wall = $clock.Elapsed.TotalSeconds
  $spent = 0.0
  $byLabel = @{}
  foreach ($id in $atEnd.Keys) {
    $before = if ($atStart.ContainsKey($id)) { $atStart[$id] } else { 0.0 }
    $mine = [Math]::Max(0.0, $atEnd[$id] - $before)
    $spent += $mine
    $label = if ($labels.ContainsKey($id)) { $labels[$id] } else { "pid $id" }
    $byLabel[$label] = $(if ($byLabel.ContainsKey($label)) { $byLabel[$label] } else { 0.0 }) + $mine / $wall * 100
  }
  $who = @($byLabel.GetEnumerator() | Sort-Object Value -Descending | Select-Object -First 4 | ForEach-Object { "$($_.Key) $($_.Value.ToString("0.00", $invariant))%" }) -join ", "
  return [pscustomobject]@{
    MB        = ($memory | Measure-Object -Average).Average / 1MB
    PeakMB    = ($memory | Measure-Object -Maximum).Maximum / 1MB
    Cpu       = $spent / $wall * 100
    Processes = $largest
    DrawsPage = $drawsPage
    Who       = $who
    Holds     = @($byProcess.GetEnumerator() | Sort-Object Value -Descending | Select-Object -First 4 | ForEach-Object { "$($_.Key) $(($_.Value / 1MB).ToString("0.0", $invariant)) MB" }) -join ", "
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
    Who       = ""
    Holds     = ""
  }
}

$over = $false
function Test-Weight([string]$Label, [int]$Top, [bool]$NeedsPage, [double]$CapMB, [double]$CapCpu, [int]$Warmup = 0) {
  for ($n = 1; $n -le $Warmup; $n++) {
    $weight = Measure-Once $Top
    $cpu = $weight.Cpu.ToString("0.00", $invariant)
    $peak = $weight.PeakMB.ToString("0.0", $invariant)
    Write-Output "$Label, aquecimento $n de ${Warmup}, não conta: $cpu% de CPU de média em $Seconds s (pico $peak MB)."
    if ($weight.Who) { Write-Output "  quem gastou: $($weight.Who)" }
  }
  $weights = [System.Collections.Generic.List[object]]::new()
  for ($n = 1; $n -le $Samples; $n++) {
    $weight = Measure-Once $Top
    $weights.Add($weight)
    $mb = $weight.MB.ToString("0.0", $invariant)
    $cpu = $weight.Cpu.ToString("0.00", $invariant)
    $peak = $weight.PeakMB.ToString("0.0", $invariant)
    Write-Output "$Label, medida $n de ${Samples}: $mb MB (pico $peak MB) e $cpu% de CPU de média em $Seconds s, somando $($weight.Processes) processos."
    if ($weight.Who) { Write-Output "  quem gastou: $($weight.Who)" }
    if ($weight.Holds) { Write-Output "  no pico, a memória: $($weight.Holds)" }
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

function Get-MemoryCap([string]$Key, [double]$Current) {
  $rule = Read-Ruler $Ruler
  $weight = $rule.pesagem.PSObject.Properties[$Key]
  if ($null -eq $weight) { throw "a régua ($Ruler) não tem a pesagem '$Key'." }
  return Get-RulerCap ([double]$weight.Value.picoMB) ([double]$rule.fator) $Current
}

if ($Running -ne 0) {
  if ($Tray) {
    $capMB = if ($RulerKey) { Get-MemoryCap $RulerKey $TrayMaxMB } else { $TrayMaxMB }
    Test-Weight "a Bridge (pid $Running) na bandeja" $Running $false $capMB $TrayMaxCpu $TrayWarmup
  }
  else {
    $capMB = if ($RulerKey) { Get-MemoryCap $RulerKey $MaxMB } else { $MaxMB }
    Test-Weight "a Bridge (pid $Running)" $Running $false $capMB $MaxCpu
  }
  if ($over) { exit 1 }
  exit 0
}

if (-not (Test-Path -LiteralPath $exe)) {
  throw "não achei $exe. Monte antes: cd tauri; bun run tauri build --bundles nsis --config src-tauri/installer.conf.json (depois do scripts/stage-host.sh)"
}
if ($Glass.Count -gt 0) {
  $capGlass = Get-MemoryCap "0" $MaxMB
  Write-Output "o vidro da janela: cada vidro pesa a demonstração com 0 agentes e a janela à vista, contra a régua do '0' ($(Format-Number $capGlass) MB), em $Samples medida(s) de $Seconds s. O Nenhum é a pesagem de sempre, que pede --demo-glass nenhum porque o padrão da Bridge é o Acrylic (T11254)."
  foreach ($look in $Glass) {
    $app = Start-Process -FilePath $exe -ArgumentList "--demo", "--demo-sessions", 0, "--demo-glass", $look -PassThru
    try {
      Start-Sleep -Seconds $Settle
      if ($app.HasExited) { throw "a demonstração com o vidro $look fechou sozinha (saída $($app.ExitCode))." }
      Write-Output "vidro $($look): $(Assert-Glass $app $look)"
      Test-Weight "demonstração com 0 agentes e o vidro $look" $app.Id $true $capGlass $MaxCpu
    }
    finally {
      if (-not $app.HasExited) { & taskkill /PID $app.Id /T /F | Out-Null }
      $app.WaitForExit(10000) | Out-Null
    }
  }
  if ($over) { exit 1 }
  exit 0
}
function Get-Passages([string]$Log) {
  if (-not (Test-Path -LiteralPath $Log)) { return @() }
  $mark = "Primeira abertura: "
  return @(Select-String -LiteralPath $Log -SimpleMatch $mark -Encoding UTF8 | ForEach-Object { $_.Line.Substring($_.Line.IndexOf($mark) + $mark.Length) | ConvertFrom-Json })
}

function Wait-Passages([System.Diagnostics.Process]$App, [string]$Log, [int]$Count) {
  $clock = [System.Diagnostics.Stopwatch]::StartNew()
  while ($clock.Elapsed.TotalSeconds -lt 120) {
    if ($App.HasExited) { throw "a primeira abertura fechou sozinha (saída $($App.ExitCode))." }
    $found = @(Get-Passages $Log)
    if ($found.Count -ge $Count) { return $found }
    Start-Sleep -Seconds 1
  }
  throw "em 120 s, a primeira abertura devia ter escrito $Count medida(s) no log ($Log), e escreveu $($found.Count)."
}

if ($FirstOpen.Count -gt 0) {
  Add-Type -AssemblyName Microsoft.VisualBasic
  Add-Type -Namespace Weigh -Name Window -MemberDefinition '[DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr window, int how); [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr window);'
  $maxDropped = 16
  $maxLongTasks = 1
  $capOpen = Get-MemoryCap "0" $MaxMB
  foreach ($rate in $FirstOpen) {
    $overBefore = $over
    $over = $false
    $name = "a tela de login a $rate quadros por segundo"
    $options = @("--demo", "--demo-glass", "nenhum", "--demo-first-open", "login", "--demo-first-open-measure")
    if ($rate -eq 60) { $options += "--demo-first-open-60" }
    $app = Start-Process -FilePath $exe -ArgumentList $options -PassThru
    $folder = Join-Path ([System.IO.Path]::GetTempPath()) "bridge-demo-$($app.Id)"
    $log = Join-Path $folder "Logs\bridge.log"
    try {
      Start-Sleep -Seconds $Settle
      $app.Refresh()
      [Microsoft.VisualBasic.Interaction]::AppActivate($app.Id)
      $before = (Wait-Passages $app $log 1).Count
      Test-Weight $name $app.Id $true $capOpen $MaxCpu
      $seen = @(Wait-Passages $app $log ($before + 1))
      foreach ($one in $seen) {
        Write-Output "$($name): $($one.frames) quadros em $($one.seconds) s, $($one.droppedFrames) perdidos; o desenho leva $($one.drawUsMedian) µs (o maior, $($one.drawUsLongest)); $($one.longTasks) tarefa(s) longa(s), a maior de $($one.longestTaskMs) ms."
      }
      $judged = @($seen | Select-Object -Skip $before)
      foreach ($one in $judged) {
        if ($one.frames -lt $rate * $one.seconds * 0.5) { Write-Output "  a animação não correu durante a medida ($($one.frames) quadros): o peso não vale."; $over = $true }
        if ($one.droppedFrames -gt $maxDropped) { Write-Output "  perdeu $($one.droppedFrames) quadros, e o teto do trace é $maxDropped."; $over = $true }
        if ($one.longTasks -gt $maxLongTasks) { Write-Output "  teve $($one.longTasks) tarefas longas, e o teto do trace é $maxLongTasks."; $over = $true }
      }
      if ($rate -eq 60) {
        Write-Output "a 60, $(if ($over) { 'passa de algum teto: fica a 30' } else { 'cabe nos tetos' }). Esta medida só informa."
        $over = $overBefore
        continue
      }
      $app.Refresh()
      $handle = $app.MainWindowHandle
      [void][Weigh.Window]::ShowWindow($handle, 6)
      Start-Sleep -Seconds 3
      if (-not [Weigh.Window]::IsIconic($handle)) { throw "a janela ($handle) devia estar minimizada, e não está: a medida não prova nada." }
      $said = @(Select-String -LiteralPath $log -SimpleMatch "A página " -Encoding UTF8 | ForEach-Object { $_.Line })
      Write-Output "minimizada de verdade (IsIconic). O que o log diz da página: $($said -join ' | ')"
      $count = @(Get-Passages $log).Count
      Test-Weight "a tela de login com a janela minimizada" $app.Id $true $capOpen $MaxCpu
      $more = @(Get-Passages $log).Count - $count
      if ($more -gt 0) { Write-Output "  com a janela minimizada, a animação devia parar, e desenhou o bastante pra $more medida(s)."; $over = $true }
      else { Write-Output "minimizada, a animação parou: nenhuma medida nova em $($Samples * $Seconds) s, e à vista sai uma a cada 25 s." }
      $over = $over -or $overBefore
    }
    finally {
      if (-not $app.HasExited) { & taskkill /PID $app.Id /T /F | Out-Null }
      $app.WaitForExit(10000) | Out-Null
      if (Test-Path -LiteralPath $folder) { Remove-Item -LiteralPath $folder -Recurse -Force -ErrorAction SilentlyContinue }
    }
  }
  if ($over) { exit 1 }
  exit 0
}
if ($Only -contains "tunel") {
  $capHost = Get-MemoryCap "anfitriao" 0
  $capBoth = (Get-MemoryCap "0" $MaxMB) + $capHost
  $hostId = 0
  $app = Start-Process -FilePath $exe -ArgumentList "--demo", "--demo-sessions", 0, "--demo-glass", "nenhum", "--demo-tunnel" -PassThru
  $tunnelLog = Join-Path ([System.IO.Path]::GetTempPath()) "bridge-demo-$($app.Id)\Logs\bridge.log"
  try {
    Start-Sleep -Seconds $Settle
    if ($app.HasExited) { throw "a demonstração com o túnel fechou sozinha (saída $($app.ExitCode))." }
    $hosts = @(Get-CimInstance Win32_Process -Filter "Name = 'bridge-host.exe' AND ParentProcessId = $($app.Id)")
    if ($hosts.Count -ne 1) { throw "esperava um bridge-host.exe filho da Bridge e achei $($hosts.Count)." }
    $hostId = [int]$hosts[0].ProcessId
    if (-not (Select-String -LiteralPath $tunnelLog -SimpleMatch "bridge-host: aberto." -Quiet)) { throw "o que o túnel diz devia chegar ao log da Bridge ($tunnelLog), e não chegou." }
    Write-Output "o que o túnel diz chegou ao log da Bridge."
    for ($i = 0; $i -lt 30 -and -not (Select-String -LiteralPath $tunnelLog -SimpleMatch "bridge-host: o servidor da pesagem respondeu." -Quiet); $i++) { Start-Sleep -Seconds 1 }
    if (-not (Select-String -LiteralPath $tunnelLog -SimpleMatch "bridge-host: o servidor da pesagem respondeu." -Quiet)) { throw "o túnel só pesa o uso real com um relé e um servidor por HTTPS, e o servidor não respondeu: a medida não valia." }
    Test-Weight "o túnel sozinho" $hostId $false $capHost $MaxCpu
    Test-Weight "a Bridge com o túnel, 0 agentes" $app.Id $true $capBoth $MaxCpu
    & taskkill /PID $app.Id /F | Out-Null
    $app.WaitForExit(10000) | Out-Null
    for ($i = 0; $i -lt 20 -and (Get-Process -Id $hostId -ErrorAction SilentlyContinue); $i++) { Start-Sleep -Milliseconds 500 }
    if (Get-Process -Id $hostId -ErrorAction SilentlyContinue) { throw "a Bridge morreu e o bridge-host.exe (pid $hostId) continuou aberto 10 s depois." }
    Write-Output "a Bridge morreu à força, e o túnel saiu sozinho."
    $start = [System.Diagnostics.ProcessStartInfo]::new((Join-Path (Split-Path $exe -Parent) "bridge-host.exe"), "--weigh-alone")
    $start.UseShellExecute = $false
    $start.RedirectStandardInput = $true
    $alone = [System.Diagnostics.Process]::Start($start)
    try {
      Start-Sleep -Seconds $Settle
      if ($alone.HasExited) { throw "o túnel sem servidor fechou sozinho (saída $($alone.ExitCode))." }
      Test-Weight "o túnel sem servidor nem relé" $alone.Id $false (Get-MemoryCap "anfitriaoSemServidor" 0) $MaxCpu
    }
    finally {
      if (-not $alone.HasExited) { $alone.Kill() }
      $alone.WaitForExit(10000) | Out-Null
    }
  }
  finally {
    if (-not $app.HasExited) { & taskkill /PID $app.Id /T /F | Out-Null }
    $app.WaitForExit(10000) | Out-Null
    if ($hostId -ne 0) { Get-Process -Id $hostId -ErrorAction SilentlyContinue | Where-Object { $_.ProcessName -eq "bridge-host" } | Stop-Process -Force -ErrorAction SilentlyContinue }
  }
  if ($over) { exit 1 }
  exit 0
}
$rule = Read-Ruler $Ruler
$cap0 = Format-Number (Get-MemoryCap "0" $MaxMB)
$cap5 = Format-Number (Get-MemoryCap "5" $MaxMB)
$capTray = Format-Number (Get-MemoryCap "bandeja" $TrayMaxMB)
Write-Output "a régua (scripts/regua-windows.json, medida no main $($rule.sha.Substring(0, 7))): o pico de memória vai até a base ×$(Format-Number ([double]$rule.fator)), ou $MaxMB MB se for menos ($cap0 MB com 0 agentes, $cap5 MB com 5), e na bandeja ou $TrayMaxMB MB se for menos ($capTray MB). A CPU fica fora da régua do CI, porque a mediana do mesmo código varia de 0,14% a 0,60% no runner: o teto dela segue $MaxCpu%, e o +25% dela se confere no Windows de verdade (W10)."
foreach ($sessions in @("0", "5" | Where-Object { $Only -contains $_ })) {
  $app = Start-Process -FilePath $exe -ArgumentList "--demo", "--demo-sessions", $sessions, "--demo-glass", "nenhum" -PassThru
  try {
    Start-Sleep -Seconds $Settle
    if ($app.HasExited) { throw "a demonstração com $sessions agentes fechou sozinha (saída $($app.ExitCode))." }
    Test-Weight "demonstração com $sessions agentes" $app.Id $true (Get-MemoryCap "$sessions" $MaxMB) $MaxCpu
  }
  finally {
    if (-not $app.HasExited) { & taskkill /PID $app.Id /T /F | Out-Null }
    $app.WaitForExit(10000) | Out-Null
  }
}
if ($Only -notcontains "bandeja") {
  if ($over) { exit 1 }
  exit 0
}
$tucked = Start-Process -FilePath $exe -ArgumentList "--demo", "--demo-sessions", 5, "--na-bandeja", "--demo-glass", "nenhum" -PassThru
$tuckedFolder = Join-Path ([System.IO.Path]::GetTempPath()) "bridge-demo-$($tucked.Id)"
$tuckedLog = Join-Path $tuckedFolder "Logs\bridge.log"
try {
  for ($i = 0; $i -lt 40 -and -not ((Test-Path -LiteralPath $tuckedLog) -and (Select-String -LiteralPath $tuckedLog -SimpleMatch "parou: a janela" -Quiet)); $i++) {
    Start-Sleep -Milliseconds 500
  }
  if (-not ((Test-Path -LiteralPath $tuckedLog) -and (Select-String -LiteralPath $tuckedLog -SimpleMatch "parou: a janela" -Quiet))) {
    throw "aberta na bandeja, a demonstração devia começar com a página parada, e o log ($tuckedLog) não ganhou a linha com 'parou: a janela'."
  }
  Start-Sleep -Seconds $Settle
  if ($tucked.HasExited) { throw "a demonstração na bandeja fechou sozinha (saída $($tucked.ExitCode))." }
  $tucked.Refresh()
  if ($tucked.MainWindowTitle -eq "Bridge") { throw "aberta com --na-bandeja, a demonstração devia ficar sem janela, e a janela 'Bridge' está à vista." }
  Test-Weight "demonstração com 5 agentes, na bandeja" $tucked.Id $true (Get-MemoryCap "bandeja" $TrayMaxMB) $TrayMaxCpu $TrayWarmup
  $tucked.Refresh()
  if ($tucked.MainWindowTitle -eq "Bridge") { throw "a janela da demonstração saiu da bandeja durante a medida: a medida da bandeja não vale." }
}
finally {
  if (-not $tucked.HasExited) { & taskkill /PID $tucked.Id /T /F | Out-Null }
  $tucked.WaitForExit(10000) | Out-Null
  if (Test-Path -LiteralPath $tuckedFolder) { Remove-Item -LiteralPath $tuckedFolder -Recurse -Force -ErrorAction SilentlyContinue }
}
if ($over) { exit 1 }
