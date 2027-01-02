param([Parameter(Mandatory)][string]$Claude, [Parameter(Mandatory)][string]$Shots, [int]$Minutes = 300, [int]$Team = 6, [double]$MaxMB = 150, [double]$MaxGrowth = 1.25, [double]$MaxClimbMB = 10, [int]$LoadSeconds = 60)
$ErrorActionPreference = "Stop"
if ($env:GITHUB_ACTIONS -ne "true") { throw "instala a Bridge, põe um claude imitado na pasta da pessoa e carrega em botões: só corre no CI." }
. (Join-Path $PSScriptRoot "windows-clear.ps1")
. (Join-Path $PSScriptRoot "window-hands.ps1")
$root = Split-Path $PSScriptRoot -Parent
$place = Join-Path $env:LOCALAPPDATA "Bridge"
$data = Join-Path $env:APPDATA "KiwiBridge"
$program = Join-Path $env:USERPROFILE ".local\bin\claude.exe"
$work = Join-Path $env:RUNNER_TEMP "bridge-day-$PID"
$log = Join-Path $place "Logs\bridge.log"
$app = $null
$turn = 0
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
$port = 9333
$policy = "HKLM:\Software\Policies\Microsoft\Edge\WebView2\AdditionalBrowserArguments"
$page = Join-Path $root "tauri\tools\page.ts"

foreach ($used in $place, $data, $program) {
  if (Test-Path -LiteralPath $used) { throw "esta máquina não está limpa: já há $used" }
}
foreach ($other in "rex", "wsl") {
  if (Get-Process -Name $other -ErrorAction SilentlyContinue) { throw "o dia é sem Rex nem WSL, e há um $other aberto." }
}
$installers = @(Get-ChildItem -LiteralPath (Join-Path $root "tauri\target\installer") -Filter "*-setup.exe" -File -Recurse)
if ($installers.Count -ne 1) { throw "devia haver um instalador, e há $($installers.Count)." }
New-Item -ItemType Directory -Force -Path $Shots, $work, $data, (Split-Path $program -Parent) | Out-Null
$Shots = (Resolve-Path -LiteralPath $Shots).Path
$table = Join-Path $Shots "day.tsv"

function Get-Agents {
  $said = (& $program agents --json --all) -join "`n"
  if ($LASTEXITCODE -ne 0) { throw "o claude imitado saiu com $LASTEXITCODE." }
  return @($said | ConvertFrom-Json)
}

function Invoke-Page([string[]]$asked) {
  $said = @(& bun $page $port @asked 2>&1 | ForEach-Object { "$_" })
  if ($LASTEXITCODE -ne 0) { throw "a página não fez '$($asked -join ' ')': $($said -join ' ')" }
  return $said
}

function Get-Words {
  $app.Refresh()
  if ($app.HasExited) { throw "a Bridge fechou sozinha." }
  return @(Invoke-Page @("words"))
}

function Test-Says([string]$words) { return @(Get-Words | Where-Object { "$_".Contains($words) }).Count -gt 0 }

function Push-Button([string]$name) {
  Wait-Until "haver '$name'" { @(Get-Words) -ccontains $name }
  $null = Invoke-Page @("press", $name)
}

function Set-Field([string]$name, [string]$text) {
  Wait-Until "haver o campo '$name'" { Test-Says $name }
  $null = Invoke-Page @("type", $name, $text)
}

function Get-Life([int]$id) {
  $lives = Get-Process -Id $id -ErrorAction SilentlyContinue
  if ($null -eq $lives) { return $null }
  return "$id $($lives.StartTime.ToUniversalTime().ToString('o'))"
}

function Add-Agent {
  $before = @(Get-Agents | ForEach-Object { $_.sessionId })
  Push-Button "Agente"
  Wait-Until "a folha do novo agente" { Test-Says "Novo agente no Windows" }
  Set-Field "Mensagem inicial" "começo da volta $turn"
  Push-Button "Abrir"
  Wait-Until "a folha fechar" { -not (Test-Says "Novo agente no Windows") }
  $new = @(Get-Agents | Where-Object { $before -notcontains $_.sessionId })
  if ($new.Count -ne 1) { throw "devia haver um agente novo, e há $($new.Count)." }
  $life = Get-Life $new[0].pid
  if (-not $life) { throw "o agente $($new[0].name) abriu sem processo." }
  $mine.Add([pscustomobject]@{ Name = $new[0].name; Session = $new[0].sessionId; Id = $new[0].id; Life = $life; Heard = 0 })
  Wait-Until "'$($new[0].name)' na lista" { Test-Says "Enviar mensagem ao agente $($new[0].name)" }
}

function Send-Words($agent) {
  $words = "recado da volta $turn"
  Push-Button "Enviar mensagem ao agente $($agent.Name)"
  Set-Field "Mensagem pra $($agent.Name)" "$words, [kb:subagente v$turn]"
  Push-Button "Enviar"
  Wait-Until "o recado ser entregue" { Test-Says "Entregue." }
  Push-Button "Fechar"
  Wait-Until "a caixa de $($agent.Name) fechar" { -not (Test-Says "Mensagem pra $($agent.Name)") }
  Wait-Until "$($agent.Name) acabar o trabalho" { @(Get-Agents | Where-Object { $_.sessionId -ceq $agent.Session -and $_.status -ceq "idle" }).Count -eq 1 }
  $talk = @(Get-ChildItem -LiteralPath (Join-Path $work ".claude\projects") -Recurse -File -Filter "$($agent.Session).jsonl")
  if ($talk.Count -ne 1) { throw "devia haver uma conversa de $($agent.Name), e há $($talk.Count)." }
  $times = @(Get-Content -LiteralPath $talk[0].FullName -Encoding UTF8 | Where-Object { $_.Contains('"type":"user"') -and $_.Contains("$words,") }).Count
  if ($times -ne 1) { throw "o recado da volta $turn devia estar uma vez na conversa de $($agent.Name), e está $times." }
  $agent.Heard++
}

function Restore-Agent($agent) {
  & $program stop $agent.Id | Out-Null
  Push-Button "Retomar o agente $($agent.Name)"
  Wait-Until "$($agent.Name) voltar" { @(Get-Agents | Where-Object { $_.sessionId -ceq $agent.Session -and $_.pid }).Count -eq 1 }
  $life = Get-Life (@(Get-Agents | Where-Object { $_.sessionId -ceq $agent.Session })[0].pid)
  if (-not $life -or $life -ceq $agent.Life) { throw "$($agent.Name) não voltou com um processo novo: $life." }
  $agent.Life = $life
  Wait-Until "'$($agent.Name)' voltar a receber mensagens" { Test-Says "Enviar mensagem ao agente $($agent.Name)" }
}

function Stop-Agent($agent) {
  Push-Button "Parar o agente $($agent.Name)"
  Push-Button "Parar"
  Wait-Until "'$($agent.Name)' sair da lista" { -not (Test-Says "Parar o agente $($agent.Name)") }
  Wait-Until "$($agent.Name) parar" { @(Get-Agents | Where-Object { $_.sessionId -ceq $agent.Session }).Count -eq 0 }
  [void]$mine.Remove($agent)
}

function Assert-Nobody-Lost {
  $there = @(Get-Agents)
  if ($mine.Count -ne $Team) { throw "o time devia ter $Team agentes, e tem $($mine.Count)." }
  foreach ($agent in $mine) {
    $one = @($there | Where-Object { $_.sessionId -ceq $agent.Session })
    if ($one.Count -ne 1) { throw "perdeu-se $($agent.Name): está $($one.Count) vezes na lista do Claude." }
    if (-not $one[0].pid -or (Get-Life $one[0].pid) -cne $agent.Life) { throw "$($agent.Name) já não é o mesmo processo: era $($agent.Life)." }
  }
  if ($there.Count -ne $mine.Count) { throw "deviam ser $($mine.Count) agentes, e são $($there.Count)." }
  $words = @(Get-Words)
  foreach ($agent in $mine) {
    if (@($words | Where-Object { "$_" -ceq "Enviar mensagem ao agente $($agent.Name)" }).Count -ne 1) { throw "a janela não mostra $($agent.Name) uma vez." }
  }
}

function Get-Weight {
  $all = @(Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId, Name)
  $ours = [System.Collections.Generic.HashSet[int]]::new()
  [void]$ours.Add($app.Id)
  do {
    $grew = $false
    foreach ($one in $all) {
      if ($one.Name -in "msedgewebview2.exe", "bridge-host.exe" -and $ours.Contains([int]$one.ParentProcessId) -and $ours.Add([int]$one.ProcessId)) { $grew = $true }
    }
  } while ($grew)
  if ($ours.Count -lt 2) { throw "só achei $($ours.Count) processo da Bridge: o peso não queria dizer nada." }
  $bytes = (Get-CimInstance Win32_PerfRawData_PerfProc_Process -Property IDProcess, WorkingSetPrivate | Where-Object { $ours.Contains([int]$_.IDProcess) } | Measure-Object -Property WorkingSetPrivate -Sum).Sum
  return [math]::Round($bytes / 1MB, 1)
}

function Get-Middle([double[]]$numbers) {
  $sorted = @($numbers | Sort-Object)
  return $sorted[[int][math]::Floor($sorted.Count / 2)]
}

function Get-Hour([double]$from) {
  $hour = @(for ($at = 0; $at -lt $weights.Count; $at++) { if ($marks[$at] -ge $from -and $marks[$at] -lt $from + 60) { $weights[$at] } })
  if ($hour.Count -lt 20) { throw "na hora que começa aos $from minutos só há $($hour.Count) pesos." }
  return Get-Middle $hour
}

$mine = [System.Collections.Generic.List[object]]::new()
$weights = [System.Collections.Generic.List[double]]::new()
$marks = [System.Collections.Generic.List[double]]::new()
$sent = 0
$back = 0
$changed = 0
try {
  Copy-Item -LiteralPath $Claude -Destination $program
  Copy-Item -LiteralPath (Join-Path $root "Tests\shared\kept\core\settings\1.json") -Destination (Join-Path $data "settings.json")
  $env:KB_FAKE_CLAUDE_HOME = $work
  $env:KB_FAKE_CLAUDE_LIVES = "1"
  $env:BRIDGE_LANGUAGE = "pt"
  $setup = Start-Process -FilePath $installers[0].FullName -ArgumentList "/S" -PassThru
  $null = $setup.Handle
  if (-not $setup.WaitForExit(120000) -or $setup.ExitCode -ne 0) { throw "o instalador não acabou bem." }
  New-Item -Path $policy -Force | Out-Null
  New-ItemProperty -Path $policy -Name "bridge.exe" -Value "--remote-debugging-port=$port" -Force | Out-Null
  Clear-OtherWindows 0
  $app = Start-Process -FilePath (Join-Path $place "bridge.exe") -PassThru
  $null = $app.Handle
  while ($mine.Count -lt $Team) { Add-Agent }
  (Save-Window "day-start").Dispose()
  "volta`tminuto`tagentes`tMB`tlog" | Set-Content -LiteralPath $table -Encoding UTF8

  $day = [System.Diagnostics.Stopwatch]::StartNew()
  while ($day.Elapsed.TotalMinutes -lt $Minutes) {
    $turn++
    $began = $day.Elapsed.TotalSeconds
    Send-Words $mine[$turn % $mine.Count]
    $sent++
    if ($turn % 3 -eq 0) { Restore-Agent $mine[($turn + 1) % $mine.Count]; $back++ }
    if ($turn % 5 -eq 0) { Stop-Agent $mine[0]; Add-Agent; $changed++ }
    Assert-Nobody-Lost
    $weight = Get-Weight
    $weights.Add($weight)
    $marks.Add($day.Elapsed.TotalMinutes)
    "$turn`t$([math]::Round($day.Elapsed.TotalMinutes, 1))`t$($mine.Count)`t$weight`t$((Get-Item -LiteralPath $log).Length)" | Add-Content -LiteralPath $table -Encoding UTF8
    if ($weight -gt $MaxMB) { throw "a Bridge pesa $weight MB, e o teto é $MaxMB." }
    if ($turn % 30 -eq 0) { (Save-Window "day-$turn").Dispose() }
    $left = 45 - ($day.Elapsed.TotalSeconds - $began)
    if ($left -gt 0) { Start-Sleep -Seconds $left }
  }

  (Save-Window "day-end").Dispose()
  if ($back -eq 0 -or $changed -eq 0 -or $weights.Count -lt 8) { throw "o dia foi curto demais para provar: $turn voltas." }
  $part = [int][math]::Floor($weights.Count / 4)
  $morning = Get-Middle $weights.GetRange(0, $part).ToArray()
  $evening = Get-Middle $weights.GetRange($weights.Count - $part, $part).ToArray()
  if ($evening -gt $morning * $MaxGrowth) { throw "a memória cresceu de $morning para $evening MB." }
  $climb = "O dia foi curto para comparar horas."
  if ($Minutes -ge 180) {
    $second = Get-Hour 60
    $last = Get-Hour ($Minutes - 60)
    if ($last - $second -gt $MaxClimbMB) { throw "da segunda hora para a última a memória subiu de $second para $last MB, e o limite são $MaxClimbMB." }
    $climb = "Na segunda hora $second MB, na última $last."
  }
  Write-Host "day-windows: em $([math]::Round($day.Elapsed.TotalMinutes)) minutos, com $Team agentes imitados e sem Rex nem WSL, a Bridge entregou $sent recados, retomou $back agentes e trocou $changed por novos. Nenhum se perdeu. Memória: $morning MB no primeiro quarto, $evening no último, pico de $(($weights | Measure-Object -Maximum).Maximum). $climb Os cliques foram por dentro da página: o peso de ler a janela por acessibilidade, como faz um leitor de tela, fica fora desta medida."
}
catch {
  $why = $_
  try { (Save-Window "day-failed").Dispose() } catch { Write-Host "sem imagem da falha: $($_.Exception.Message)" }
  if (Test-Path -LiteralPath $log) { Get-Content -LiteralPath $log -Encoding UTF8 -Tail 60 | Write-Host }
  throw "na volta $turn, $why"
}
finally {
  Get-Process -Name bridge, bridge-host, claude -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
  Remove-Item -LiteralPath $policy -Recurse -Force -ErrorAction SilentlyContinue
}
