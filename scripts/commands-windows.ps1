param([Parameter(Mandatory)][string]$Shipped, [Parameter(Mandatory)][string]$Imitated, [Parameter(Mandatory)][string]$Fake, [Parameter(Mandatory)][string]$FakeMac, [Parameter(Mandatory)][string]$Shots, [int]$LoadSeconds = 60)
$ErrorActionPreference = "Stop"
if ($env:GITHUB_ACTIONS -ne "true") { throw "faz de Mac, põe um claude imitado na pasta da pessoa e carrega em botões: só corre no CI." }
. (Join-Path $PSScriptRoot "buttons-hands.ps1")
New-Item -ItemType Directory -Force -Path $Shots | Out-Null
$Shipped = (Resolve-Path -LiteralPath $Shipped).Path
$Imitated = (Resolve-Path -LiteralPath $Imitated).Path
$Fake = (Resolve-Path -LiteralPath $Fake).Path
$FakeMac = (Resolve-Path -LiteralPath $FakeMac).Path
$Shots = (Resolve-Path -LiteralPath $Shots).Path
$claude = Join-Path $env:USERPROFILE ".local\bin\claude.exe"
$log = Join-Path $env:LOCALAPPDATA "Bridge\Logs\bridge.log"
$place = Join-Path $env:USERPROFILE "kb-commands-$PID"
$fakeHome = Join-Path $place "claude"
$macData = Join-Path $place "mac"
$arrives = Join-Path $place "side-project"
$newFolder = Join-Path $place "pasta-nova"
$orders = Join-Path $macData "pedidos.jsonl"
$approve = "Aprovar com o Windows Hello"
$trust = "Confiar na pasta e abrir"
$bridge = $null
$macProcess = $null
$step = "preparar"
$manyAgents = "vários agentes, conferidos a seguir"
$stops = '{"session":"0a0a0003-0000-4000-8000-00000000c0de"}'

function Start-Step([string]$what) {
  $script:step = $what
  Write-Host "commands-windows: $what"
}

function Get-Orders([string]$what) {
  if (-not (Test-Path -LiteralPath $orders)) { return }
  Get-Content -LiteralPath $orders -Encoding UTF8 | ForEach-Object { $_ | ConvertFrom-Json } | Where-Object { $_.what -ceq $what }
}

function Assert-Nothing([string]$why) {
  $done = @(Get-Orders "fez")
  if ($done.Count -ne 0) { throw "$why E o Mac imitado fez: $($done.action -join ', ')." }
}

function Assert-EscapeKeeps {
  $refuse = @(Get-Elements | Where-Object { $_.Current.Name -ceq "Recusar" })[0]
  $box = $refuse.Current.BoundingRectangle
  $row = $box.Y + $box.Height / 2
  $window = [System.Windows.Automation.AutomationElement]::FromHandle($bridge.MainWindowHandle).Current.BoundingRectangle
  $places = [ordered]@{
    "no botão Recusar"    = { $refuse.SetFocus() }
    "no fundo"            = { Push-Mouse ($window.X + 40) $row }
    "no branco do cartão" = { Push-Mouse $box.X ($box.Y + $box.Height + 7) }
  }
  foreach ($place in $places.Keys) {
    & $places[$place]
    Start-Sleep -Milliseconds 300
    foreach ($time in 1, 2, 3) { [System.Windows.Forms.SendKeys]::SendWait("{ESC}"); Start-Sleep -Milliseconds 500 }
    if (-not (Test-Says $approve)) { throw "com o foco $place, a tecla Esc escondeu o pedido de aprovação, e ele continua à espera." }
    Write-Host "  três Esc com o foco ${place}: o pedido continua à vista"
  }
}

function Assert-Order([string]$card, [string]$action, [string]$want, [scriptblock]$click, [string]$shot = "") {
  if (-not $want) { throw "falta dizer o pedido exato que $action tem de levar." }
  $before = @(Get-Orders "fez").Count
  & $click
  Wait-Says $approve
  Wait-Says $card
  if ($shot) { Save-Window $shot }
  if (@(Get-Orders "fez").Count -ne $before) { throw "o Mac imitado fez $action antes de a pessoa aprovar." }
  Push-Button $approve
  Wait-Until "o Mac imitado fazer $action" { @(Get-Orders "fez").Count -gt $before }
  $done = @(Get-Orders "fez")
  if ($done.Count -ne $before + 1 -or $done[-1].action -cne $action) { throw "devia fazer $action uma vez, e fez: $(@($done | Select-Object -Skip $before).action -join ', ')." }
  $asked = $done[-1].args
  $said = $asked | ConvertTo-Json -Compress
  Write-Host "  ao Mac chegou $action $said"
  if ($want -cne $manyAgents -and $said -cne $want) { throw "o cartão dizia '$card', e ao Mac chegou $action $said em vez de $want." }
  return $asked
}

function Assert-Here([string[]]$want) {
  $script:here = ""
  $wanted = ($want | Sort-Object) -join ", "
  Wait-Until "o Windows ficar com '$wanted'" { $script:here = (@(Get-Agents | Where-Object { $_.pid }).name | Sort-Object) -join ", "; $script:here -ceq $wanted }
}

function Wait-OnMac([string[]]$names) {
  foreach ($one in $names) { Wait-Says "Parar o agente $one no Mac" }
}

function Move-OwnToMac {
  $mine = @(Get-Agents | Where-Object { $_.name -ceq $own })
  $one = @{ session = $mine[0].sessionId } | ConvertTo-Json -Compress
  $null = Assert-Order "Mandar $own pro Mac" "crossing.toMac" $one { Push-Button "Mandar o agente $own pro Mac" }
  Wait-Says "Foi pro Mac."
  Wait-OnMac $own
  return $one
}

try {
  foreach ($used in @($claude, (Join-Path $env:APPDATA "KiwiBridge"), $log)) {
    if (Test-Path -LiteralPath $used) { throw "já existe $used, e a prova começa numa máquina onde a Bridge nunca abriu." }
  }
  New-Item -ItemType Directory -Force -Path (Split-Path $claude), $fakeHome, $macData, $arrives, $newFolder | Out-Null
  Copy-Item -LiteralPath $Fake -Destination $claude
  $env:KB_FAKE_CLAUDE_HOME = $fakeHome
  $env:KB_FAKE_CLAUDE_MAY_TURN_OFF = "1"
  $env:BRIDGE_LANGUAGE = "pt"

  Start-Step "o app que se entrega abre, e um Mac imitado liga-se a ele"
  $App = $Shipped
  Open-Bridge
  $question = "Não, eu decido a cada vez"
  Wait-Until "chegar à pergunta da primeira vez" {
    if (Test-Says $question) { return $true }
    foreach ($onward in @("Pular", "Começar")) {
      $press = Find-Button $onward
      if ($press -is [System.Windows.Automation.InvokePattern]) { $press.Invoke(); break }
    }
    $false
  }
  Push-Button $question
  Wait-Gone $question
  $macProcess = Start-Process -FilePath $FakeMac -ArgumentList "--data", $macData, "--claude", $claude, "--folder", $arrives -RedirectStandardError (Join-Path $Shots "mac-imitado.txt") -WindowStyle Hidden -PassThru
  $null = $macProcess.Handle
  Push-Button "Agentes"
  Wait-OnMac "b-vem", "b-ouve", "b-para"
  Save-Window "commands-1-linked"

  Start-Step "recusar o pedido no app que se entrega"
  Push-Button "Parar o agente b-para no Mac"
  Wait-Says $approve
  Save-Window "commands-2-card"
  Push-Button "Recusar"
  Wait-Says "Você recusou o pedido: nada mudou no Mac."
  Assert-Nothing "A pessoa recusou."

  Start-Step "aprovar no app que se entrega, num Windows sem Windows Hello"
  Push-Button "Parar o agente b-para no Mac"
  Push-Button $approve
  Wait-Until "o app dizer que o Windows Hello não assinou" { @(Get-Words | Where-Object { $_ -and $_.StartsWith("O Windows Hello", [StringComparison]::Ordinal) -and $_.EndsWith("nada mudou no Mac.", [StringComparison]::Ordinal) }).Count -gt 0 }
  Save-Window "commands-3-no-hello"
  Assert-Nothing "Sem o Windows Hello, nada se manda."
  if (@(Get-Orders "recusou").Count -ne 0) { throw "o app mandou o pedido sem assinatura." }

  Start-Step "trocar a pasta padrão em Ajustes, e abrir o agente seguinte"
  Push-Button "Ajustes"
  Push-Button "Trocar…"
  Set-Field "Caminho da nova pasta padrão" $newFolder
  Push-Button "Confiar e usar"
  Wait-Gone "Caminho da nova pasta padrão"
  Wait-Says $newFolder
  Save-Window "commands-4-folder"
  Push-Button "Agentes"
  Push-Button "Agente"
  Wait-Says "Novo agente no Windows"
  Set-Field "Mensagem inicial" "uma conversa"
  Push-Button "Abrir"
  Wait-Until "o agente abrir" {
    if (Test-Says $trust) { throw "a pasta já tinha a confiança da pessoa, e a Bridge voltou a pedi-la." }
    -not (Test-Says "Novo agente no Windows")
  }
  $mine = @(Get-Agents)
  if ($mine.Count -ne 1 -or $mine[0].cwd -ine $newFolder) { throw "devia haver um agente em $newFolder, e há: $($mine.cwd -join ', ')." }
  $own = $mine[0].name
  Stop-Bridge

  Start-Step "a cópia com o Windows Hello imitado abre ao lado do mesmo Mac"
  $App = $Imitated
  Open-Bridge
  Push-Button "Agentes"
  Wait-OnMac "b-vem", "b-ouve", "b-para"
  Assert-Here $own

  Start-Step "abrir um agente no Mac"
  $null = Assert-Order "Abrir um agente Builder na pasta padrão do Mac" "session.start" '{"name":"b-novo","preset":"builder"}' {
    Push-Button "Agente" -Last
    Wait-Says "Novo agente no Mac"
    Set-Field "Nome" "b-novo"
    Push-Button "Abrir"
    Wait-Says $approve
    Assert-EscapeKeeps
  } "commands-card-over-sheet"
  Wait-Gone "Novo agente no Mac"
  Wait-OnMac "b-novo"

  Start-Step "enviar mensagem a um agente do Mac"
  $null = Assert-Order "Enviar uma mensagem pra b-ouve no Mac" "session.message" '{"message":"olá, do Windows","session":"0a0a0002-0000-4000-8000-00000000c0de"}' {
    Push-Button "Enviar mensagem ao agente b-ouve"
    Set-Field "Mensagem pra b-ouve" "olá, do Windows"
    Push-Button "Enviar"
  }
  Wait-Says "Entregue."
  Push-Button "Fechar"

  Start-Step "parar um agente do Mac"
  $null = Assert-Order "Parar b-para no Mac" "session.stop" $stops { Push-Button "Parar o agente b-para no Mac" }
  Wait-Says "Parou no Mac."
  Wait-Gone "Parar o agente b-para no Mac"
  Save-Window "commands-5-stopped"

  foreach ($way in @(@("Desligar tudo", "Desligar tudo no Mac", "O Mac desligou tudo.", "{}"), @("Desligar agora, sem esperar", "Desligar tudo no Mac agora, sem esperar", "O Mac desligou tudo, sem esperar.", '{"now":true}'))) {
    Start-Step "no Mac, '$($way[0])', e religar"
    $null = Assert-Order $way[1] "mac.park" $way[3] {
      Push-Button "Desligar tudo"
      Wait-Says "Desligar todos os agentes do Mac?"
      Push-Button $way[0] -Last
    }
    Wait-Says $way[2]
    Wait-Gone "Parar o agente b-vem no Mac"
    $null = Assert-Order "Religar o Mac" "mac.resume" "{}" { Push-Button "Religar o Mac" }
    Wait-Says "O Mac religou."
    Wait-OnMac "b-vem", "b-ouve", "b-novo"
  }
  Assert-Here $own

  Start-Step "desligar tudo nos dois computadores, e retomar"
  Push-Button "Ponte"
  $null = Assert-Order "Desligar tudo no Mac" "mac.park" "{}" {
    Push-Button "Desligar tudo"
    Wait-Says "Desligar todos os agentes?"
    Push-Button "Desligar tudo" -Last
  }
  Wait-Says "1 agente guardado"
  Assert-Here @()
  Save-Window "commands-6-both-off"
  $null = Assert-Order "Religar o Mac" "mac.resume" "{}" { Push-Button "Retomar" }
  Assert-Here $own
  Push-Button "Agentes"
  Wait-OnMac "b-vem", "b-ouve", "b-novo"

  Start-Step "levar o agente do Windows pro Mac"
  $null = Move-OwnToMac
  Assert-Here @()

  Start-Step "trazer todos do Mac"
  Push-Button "Ponte"
  $asked = Assert-Order "Trazer 4 agentes pra cá" "crossing.toWindowsBatch" $manyAgents {
    Push-Button "Trazer 4 pra cá"
    Wait-Until "o pedido ou a pergunta da mesma pasta" { (Test-Says $approve) -or (Test-Says "Trazer mesmo assim") }
    if (-not (Test-Says $approve)) { Push-Button "Trazer mesmo assim" }
  }
  Wait-Says "Os 4 vieram pra cá."
  Assert-Here "b-vem", "b-ouve", "b-novo", $own
  $came = (@(Get-Agents | Where-Object { $_.pid }).sessionId | Sort-Object) -join ", "
  $sent = (@($asked.sessions) | Sort-Object) -join ", "
  if ($sent -cne $came) { throw "pediram-se ao Mac as conversas $sent, e no Windows ficaram $came." }
  Save-Window "commands-7-brought"

  Start-Step "liberar o Windows, e religar"
  Push-Button "Liberar o Windows"
  Push-Button "Estacionar quem está lá e liberar"
  Wait-Says "Liberar o Windows?"
  Push-Button "Liberar o Windows" -Last
  Wait-Says "4 agentes guardados"
  Assert-Here @()
  Save-Window "commands-8-free"
  Push-Button "Religar o Windows"
  Assert-Here "b-vem", "b-ouve", "b-novo", $own
  Save-Window "commands-9-back"

  Start-Step "levar um agente pro Mac, e trazer só esse"
  Push-Button "Agentes"
  $alone = Move-OwnToMac
  Assert-Here "b-vem", "b-ouve", "b-novo"
  Push-Button "Ponte"
  $only = @{ sessions = @(($alone | ConvertFrom-Json).session) } | ConvertTo-Json -Compress
  $null = Assert-Order "Trazer $own pra cá" "crossing.toWindowsBatch" $only { Push-Button "Trazer o $own pra cá" }
  Wait-Says "Veio pra cá."
  Assert-Here "b-vem", "b-ouve", "b-novo", $own
  Save-Window "commands-10-one-back"

  $all = @(Get-Orders "fez").action -join ", "
  $want = "session.start, session.message, session.stop, mac.park, mac.resume, mac.park, mac.resume, mac.park, mac.resume, crossing.toMac, crossing.toWindowsBatch, crossing.toMac, crossing.toWindowsBatch"
  if ($all -cne $want) { throw "o Mac imitado fez '$all' em vez de '$want'." }
  if (@(Get-Orders "recusou").Count -ne 0) { throw "o Mac imitado recusou um pedido." }
  Stop-Bridge
  Write-Host "commands-windows: no app que se entrega, recusar ou não ter Windows Hello não muda nada no Mac, e a pasta padrão trocada em Ajustes vale para o agente seguinte. Numa cópia com UMA linha trocada, em que um programa assina em vez do Windows Hello, cada botão manda ao Mac só o que diz. O Mac também é imitado: ninguém aprovou nada, e isto não prova o Windows Hello nem um Mac verdadeiro."
}
catch {
  $why = $_
  try { Save-Window "commands-failed" } catch { Write-Host "sem imagem da falha: $($_.Exception.Message)" }
  foreach ($file in @($log, $orders, (Join-Path $Shots "mac-imitado.txt"))) {
    if (Test-Path -LiteralPath $file) { Write-Host "--- $(Split-Path $file -Leaf)"; Get-Content -LiteralPath $file -Encoding UTF8 -Tail 40 | Write-Host }
  }
  throw "em '$step', $why"
}
finally {
  Get-Process -Name (@("claude", "fake-mac") + $programs) -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
}
