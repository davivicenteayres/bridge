param([Parameter(Mandatory)][string]$Claude, [Parameter(Mandatory)][string]$Asks, [Parameter(Mandatory)][string]$Shots, [int]$LoadSeconds = 60)
$ErrorActionPreference = "Stop"
if ($env:GITHUB_ACTIONS -ne "true") { throw "abre o Claude Code verdadeiro na pasta da pessoa: só corre no CI." }
. (Join-Path $PSScriptRoot "windows-clear.ps1")
. (Join-Path $PSScriptRoot "window-hands.ps1")
$root = Split-Path $PSScriptRoot -Parent
$place = Join-Path $env:LOCALAPPDATA "Bridge"
$data = Join-Path $env:APPDATA "KiwiBridge"
$program = Join-Path $env:USERPROFILE ".local\bin\claude.exe"
$work = Join-Path $env:RUNNER_TEMP "bridge-list-$PID"
$log = Join-Path $place "Logs\bridge.log"
$app = $null
$team = $null
foreach ($used in $place, $data, $program, (Join-Path $env:USERPROFILE ".claude")) {
  if (Test-Path -LiteralPath $used) { throw "esta máquina não está limpa: já há $used" }
}
$installers = @(Get-ChildItem -LiteralPath (Join-Path $root "tauri\target\installer") -Filter "*-setup.exe" -File -Recurse)
if ($installers.Count -ne 1) { throw "devia haver um instalador, e há $($installers.Count)." }
New-Item -ItemType Directory -Force -Path $Shots, $work, $data, (Split-Path $program -Parent) | Out-Null
$Shots = (Resolve-Path -LiteralPath $Shots).Path
$words = @("pronto", "trabalhando", "esperando", "precisa de você", "dormindo", "parado", "falhou", "sem estado")

function Get-Real {
  $said = (& $program agents --json --all) -join "`n"
  if ($LASTEXITCODE -ne 0) { throw "o Claude Code saiu com $LASTEXITCODE." }
  $lines = foreach ($agent in @($said | ConvertFrom-Json)) {
    $word = switch ($agent.state) {
      "working" { if ($agent.status -ceq "idle") { "esperando" } else { "trabalhando" } }
      "blocked" { "precisa de você" }
      "done" { "esperando" }
      "stopped" { "parado" }
      "failed" { "falhou" }
      default { "sem estado" }
    }
    if (-not $agent.pid -and $agent.state -in "working", "blocked", "done") { $word = "dormindo" }
    "$($agent.name): $word"
  }
  return @($lines | Sort-Object) -join "`n"
}

function Get-Shown {
  $names = @((& $program agents --json --all) -join "`n" | ConvertFrom-Json | ForEach-Object { $_.name })
  $lines = foreach ($said in @(Get-Words)) {
    foreach ($name in $names) {
      foreach ($word in $words) {
        if ("$said" -cmatch "^$([regex]::Escape($name))–dentro$([regex]::Escape($word))(\d|–|agora|$)") { "${name}: $word" }
      }
    }
  }
  return @($lines | Sort-Object) -join "`n"
}

function Get-SwiftText([string]$File, [string]$Mark, [string]$End) {
  $source = [System.IO.File]::ReadAllText((Join-Path $root "Sources\BridgeCore\$File")) -replace "`r`n", "`n"
  $start = $source.IndexOf($Mark)
  if ($start -lt 0) { throw "não achei '$Mark' em $File." }
  $start += $Mark.Length
  return $source.Substring($start, $source.IndexOf($End, $start) - $start)
}

function Get-AnswerForMac {
  $script = ((Get-SwiftText "BackgroundSessions.swift" ('static let windowsScript = """' + "`n") '"""') -split "`n" -replace '^ {8}', '') -join "`n"
  foreach ($name in "firstNeed", "freshPrefix", "overPrefix") {
    $script = $script.Replace("\($name)", (Get-SwiftText "FreshSessions.swift" "static let $name = `"" '"'))
  }
  $script = $script.Replace('\\', '\')
  if ($script.Contains('\(')) { throw "o comando do Mac tem um pedaço que esta prova não sabe preencher." }
  $encoded = [Convert]::ToBase64String([System.Text.Encoding]::Unicode.GetBytes("`$ProgressPreference='SilentlyContinue'`n" + $script))
  $job = [Convert]::ToBase64String([System.Text.Encoding]::UTF8.GetBytes('{"cmdline":"agents --json --all","exe":"claude","firsts":true}'))
  $said = @($job | & powershell.exe -NoProfile -NonInteractive -OutputFormat Text -EncodedCommand $encoded) -join "`n"
  if ($LASTEXITCODE -ne 0) { throw "o comando do Mac saiu com $LASTEXITCODE." }
  return ($said -creplace [regex]::Escape($env:USERNAME), "dev") -creplace "kb-asks-\d+", "prova"
}

function Get-Shape([string]$Answer) {
  $ids = @{}
  foreach ($prefix in "kb-first:", "kb-over:") {
    $line = @($Answer -split "`n" | Where-Object { $_.StartsWith($prefix) })
    if ($line.Count -ne 1) { throw "a resposta devia ter uma linha '$prefix', e tem $($line.Count)." }
    $ids[$prefix] = @($line[0].Substring($prefix.Length).Trim() -split ",")
  }
  $lines = foreach ($agent in @($Answer.Substring($Answer.IndexOf("[")) | ConvertFrom-Json)) {
    $keys = @($agent.PSObject.Properties.Name | Sort-Object) -join ","
    "$($agent.name): $keys; $($agent.kind) $($agent.state) $($agent.status) $($agent.waitingFor); pronto $($ids["kb-first:"] -ccontains $agent.id), acabou $($ids["kb-over:"] -ccontains $agent.id)"
  }
  return @($lines | Sort-Object) -join "`n"
}

function Assert-Same-Answer-As-Kept {
  $answer = Get-AnswerForMac
  [System.IO.File]::WriteAllText((Join-Path $Shots "windows-list.json"), (@{ answer = $answer; shown = @($script:shown -split "`n") } | ConvertTo-Json))
  $kept = Get-Content -LiteralPath (Join-Path $root "Tests\shared\windows-list.json") -Raw -Encoding UTF8 | ConvertFrom-Json
  $now = Get-Shape $answer
  $then = Get-Shape $kept.answer
  if ($now -cne $then) { throw "o Claude Code já não responde ao Mac como na amostra Tests/shared/windows-list.json.`nHoje:`n$now`nNa amostra:`n$then" }
  if ((@($kept.shown) -join "`n") -cne $script:shown) { throw "a janela não mostra o que a amostra diz: $(@($kept.shown) -join ', ')" }
  Write-Host "o comando do Mac, corrido aqui, recebe a mesma resposta da amostra que os testes do Mac leem:`n$now"
}

function Assert-Same-List([string]$when) {
  Wait-Until "$when, a janela mostrar a lista do Claude Code" { $script:real = Get-Real; $script:shown = Get-Shown; $script:real -ceq $script:shown }
  Write-Host "$when, a mesma lista nos dois:`n$script:shown"
}

try {
  Copy-Item -LiteralPath $Claude -Destination $program
  Copy-Item -LiteralPath (Join-Path $root "Tests\shared\kept\core\settings\1.json") -Destination (Join-Path $data "settings.json")
  $env:BRIDGE_LANGUAGE = "pt"
  $team = Start-Process -FilePath (Resolve-Path -LiteralPath $Asks).Path -ArgumentList "--claude", "`"$program`"", "--team", "`"$work`"" -PassThru -NoNewWindow
  $null = $team.Handle
  $clock = [System.Diagnostics.Stopwatch]::StartNew()
  while (-not (Test-Path -LiteralPath (Join-Path $work "ready"))) {
    if ($team.HasExited -or $clock.Elapsed.TotalSeconds -gt 200) { throw "o Claude Code verdadeiro não pôs um agente em cada estado." }
    Start-Sleep -Milliseconds 500
  }
  $setup = Start-Process -FilePath $installers[0].FullName -ArgumentList "/S" -PassThru
  $null = $setup.Handle
  if (-not $setup.WaitForExit(120000) -or $setup.ExitCode -ne 0) { throw "o instalador não acabou bem." }
  $app = Start-Process -FilePath (Join-Path $place "bridge.exe") -PassThru
  $null = $app.Handle
  Assert-Same-List "com um agente em cada estado"
  foreach ($state in "trabalha: trabalhando", "espera: esperando", "precisa: precisa de você", "parado: parado", "volta: esperando") {
    if (($script:shown -split "`n") -cnotcontains $state) { throw "faltou o estado '$state': a prova não os via todos." }
  }
  Clear-OtherWindows $app.Id
  (Save-Window "real-list").Dispose()
  Assert-Same-Answer-As-Kept
  $waiting = @((& $program agents --json --all) -join "`n" | ConvertFrom-Json | Where-Object { $_.name -ceq "espera" })[0].id
  & $program stop $waiting | Out-Null
  Assert-Same-List "parado um agente no terminal"
  if (($script:shown -split "`n") -cnotcontains "espera: parado") { throw "a janela não mostrou que o agente parou." }
  & $program rm $waiting | Out-Null
  Assert-Same-List "tirado esse agente da lista"
  if ($script:shown.Contains("espera:")) { throw "a janela ainda mostra o agente que saiu." }
  (Save-Window "real-list-after").Dispose()
  Write-Host "real-list-windows: com o Claude Code verdadeiro e o servidor dele imitado, a janela mostra os mesmos agentes e estados que ele diz, um por cada estado, e quem acabou o turno aparece como esperando mesmo quando ele ainda o chama de working. A janela acompanha quando um para e quando um sai."
}
catch {
  $why = $_
  try { (Save-Window "real-list-failed").Dispose() } catch { Write-Host "sem imagem da falha: $($_.Exception.Message)" }
  Write-Host "Claude Code:`n$script:real`nJanela:`n$script:shown"
  if (Test-Path -LiteralPath $log) { Get-Content -LiteralPath $log -Encoding UTF8 -Tail 40 | Write-Host }
  throw $why
}
finally {
  New-Item -ItemType File -Force -Path (Join-Path $work "end") | Out-Null
  Get-Process -Name bridge, bridge-host, claude, kb-asks -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
}
