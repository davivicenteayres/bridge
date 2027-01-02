param([int]$LoadSeconds = 120, [switch]$OnlyNickname)
$ErrorActionPreference = "Stop"
if ($env:GITHUB_ACTIONS -ne "true") { throw "abre a Bridge como outro usuário, com chaves de mentira: só corre no CI." }
. (Join-Path $PSScriptRoot "windows-clear.ps1")
. (Join-Path $PSScriptRoot "window-hands.ps1")
$place = Split-Path $PSScriptRoot -Parent
$house = if ($OnlyNickname) { "$place\nickname" } else { "$place\by-hand" }
$window = "$house\window"
$Shots = "$PSScriptRoot\shots"
$profileFolder = "$env:SystemDrive\Users\kb-person"
$keysHome = Join-Path $PSScriptRoot "home.txt"
$keysHomeBefore = [System.IO.File]::ReadAllText($keysHome)
$nickname = "Pessoa dos Botoes"
$app = $null
New-Item -ItemType Directory -Force -Path $Shots | Out-Null

function Test-Words([scriptblock]$which) { @(Get-Words | Where-Object { $_ } | Where-Object $which).Count -gt 0 }

function Invoke-Terminal([string]$wish) {
  [System.IO.File]::WriteAllText("$window\wish.part", $wish)
  Move-Item -LiteralPath "$window\wish.part" -Destination "$window\wish"
  $clock = [System.Diagnostics.Stopwatch]::StartNew()
  while (-not (Test-Path -LiteralPath "$window\granted")) {
    if ($clock.Elapsed.TotalSeconds -gt 60) { throw "o outro lado não respondeu a '$wish'." }
    Start-Sleep -Milliseconds 100
  }
  $said = [System.IO.File]::ReadAllText("$window\granted")
  Remove-Item -LiteralPath "$window\granted"
  return $said
}

function Wait-Terminal([string]$text) {
  $script:screen = ""
  try { Wait-Until "o terminal do Linux dizer '$text'" { $script:screen = Invoke-Terminal "said"; $script:screen.Contains($text) } }
  catch { throw "$($_.Exception.Message) O terminal: $script:screen" }
  return $script:screen
}

function Find-Edit([string]$start) {
  foreach ($element in @(Get-Elements)) {
    try {
      $value = $null
      $isIt = $element.Current.ControlType -eq [System.Windows.Automation.ControlType]::Edit -and "$($element.Current.Name)".Trim().StartsWith($start, [System.StringComparison]::Ordinal)
      if ($isIt -and $element.TryGetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern, [ref]$value)) { return [pscustomobject]@{ Element = $element; Value = $value } }
    }
    catch [System.Windows.Automation.ElementNotAvailableException] { continue }
  }
  return $null
}

function Set-Edit([string]$start, [string]$text) {
  $script:edit = $null
  Wait-Until "haver o campo '$start'" { $script:edit = Find-Edit $start; $null -ne $script:edit }
  $script:edit.Element.SetFocus()
  $script:edit.Value.SetValue($text)
  Wait-Until "o campo '$start' ter o que se escreveu" { $now = Find-Edit $start; $null -ne $now -and $now.Value.Current.Value -ceq $text }
}

function Push-Seen([string]$name) {
  foreach ($element in @(Get-Elements)) {
    $press = $null
    try {
      if ("$($element.Current.Name)".Trim() -cne $name) { continue }
      if ($element.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern, [ref]$press)) { $press.Invoke(); return $true }
      if ($element.TryGetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern, [ref]$press)) { $press.Select(); return $true }
    }
    catch [System.Windows.Automation.ElementNotAvailableException], [System.Windows.Automation.ElementNotEnabledException] { continue }
  }
  return $false
}

function Open-Bridge {
  $sets = @("USERNAME=kb-person", "BRIDGE_LANGUAGE=pt", "USERPROFILE=$profileFolder", "HOMEPATH=\Users\kb-person", "APPDATA=$profileFolder\AppData\Roaming", "LOCALAPPDATA=$profileFolder\AppData\Local", "TEMP=$profileFolder\AppData\Local\Temp", "TMP=$profileFolder\AppData\Local\Temp")
  $null = Start-Process -FilePath "$place\bin\person.exe" -ArgumentList (@($house, "$($sets.Count)") + $sets + @("$PSScriptRoot\bridge.exe")) -WindowStyle Hidden -PassThru -RedirectStandardError "$PSScriptRoot\bridge-join-stderr.txt"
  $script:found = $null
  Wait-Until "a Bridge abrir" { $script:found = Get-Process -Name bridge -ErrorAction SilentlyContinue | Select-Object -First 1; $null -ne $script:found }
  $null = $script:found.Handle
  return $script:found
}

function Close-Bridge {
  Get-Process -Name "bridge", "bridge-host", "bridge-host-real" -ErrorAction SilentlyContinue | Where-Object { "$($_.Path)".StartsWith($PSScriptRoot, [System.StringComparison]::OrdinalIgnoreCase) } | Stop-Process -Force -ErrorAction SilentlyContinue
  Wait-Until "a Bridge fechar" { $null -eq (Get-Process -Name "bridge", "bridge-host-real" -ErrorAction SilentlyContinue) }
}

function Start-Joining([string]$by = "Juntar computador") {
  Push-Button $by
  Wait-Until "a janela esperar pelo outro" { Test-Words { $_.Contains('no outro também') } }
  Invoke-Terminal "joins" | Out-Null
  $script:mine = $null
  Wait-Until "a janela mostrar o número daqui" {
    $spelled = @(Get-Words | Where-Object { "$_" -match '^O número deste computador: (\d \d \d \d \d \d)$' })[0]
    if ($spelled) { $script:mine = ($spelled -replace '\D', '') }
    $null -ne $script:mine
  }
  $screen = Wait-Terminal "O número que o outro mostra:"
  if ($screen -notmatch 'Digite no outro computador este número: (\d{6})') { throw "o terminal não mostra o número dele: $screen" }
  $script:theirs = $Matches[1]
  Test-Steps "feito", "feito", "agora", "por fazer"
}

function Test-Steps([string[]]$states) {
  $names = "Achou o computador", "Trocou as chaves", "Conferiu os números", "Abriu a ponte"
  $wanted = 0..3 | ForEach-Object { "$($names[$_]), $($states[$_])" }
  Wait-Until "os passos ficarem: $($wanted -join '; ')" { $words = @(Get-Words); @($wanted | Where-Object { $words -cnotcontains $_ }).Count -eq 0 }
}

function Send-Numbers([string]$here) {
  Set-Edit "Digite o número que aparece no outro" $here
  Push-Button "Continuar"
  Invoke-Terminal "types $script:mine" | Out-Null
}

function Test-NothingJoined {
  Start-Sleep -Seconds 3
  if (Test-Words { $_.Contains("Os dois estão ligados") }) { throw "a janela diz que estão ligados, e não deviam." }
  if ((Invoke-Terminal "said").Contains("Os dois computadores estão juntos.")) { throw "o Linux diz que estão juntos, e não deviam." }
}

try {
  [System.IO.File]::WriteAllText($keysHome, $house)
  $known = "$profileFolder\AppData\Roaming\KiwiBridge\computers"
  New-Item -ItemType Directory -Force -Path $known | Out-Null
  foreach ($file in "computers.json", "you.json") { Set-Content -LiteralPath (Join-Path $known $file) -Value "{}" -NoNewline }
  $app = Open-Bridge
  Get-Process -Name "wslsettings" -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
  if ($OnlyNickname) {
    Wait-Until "chegar ao Perfil" {
      $words = @(Get-Words)
      foreach ($name in @("Pular", "Começar", "Não, eu decido a cada vez")) {
        if ($words -ccontains $name) { $null = Push-Seen $name; return $false }
      }
      if ($null -ne (Find-Edit "Apelido")) { return $true }
      $null = Push-Seen "Perfil"
      $false
    }
    Clear-OtherWindows $app.Id
    if ((Invoke-Terminal "knows").Contains($nickname)) { throw "o outro computador já sabia o apelido, e assim a prova não prova nada." }
    Set-Edit "Apelido" $nickname
    [System.Windows.Forms.SendKeys]::SendWait("{ENTER}")
    Wait-Until "o apelido chegar ao outro computador" { (Invoke-Terminal "knows").Contains($nickname) }
    (Save-Window "join-7-nickname-there").Dispose()
    Wait-Until "o Perfil dizer que o outro tem ponte" {
      $null = Push-Seen "Ponte"
      Start-Sleep -Seconds 1
      $null = Push-Seen "Perfil"
      Start-Sleep -Seconds 3
      Test-Words { "$_" -cmatch "^linux-so-terminalEntrou hoje.*com ponte$" }
    }
    (Save-Window "join-8-profile").Dispose()
    Write-Host "join-windows: o apelido mudado na janela do Windows chega a outro computador que manda. Esse outro é o programa da Bridge num Linux, que na prova faz de computador com janela."
    return
  }
  Wait-Until "passar a primeira abertura, e chegar à Ponte" {
    $words = @(Get-Words)
    foreach ($name in @("Pular", "Começar", "Não, eu decido a cada vez")) {
      if ($words -ccontains $name) { $null = Push-Seen $name; return $false }
    }
    if ($words -ccontains "Juntar computador") { return $true }
    $null = Push-Seen "Ponte"
    $false
  }
  Clear-OtherWindows $app.Id

  Start-Joining
  (Save-Window "join-1-numbers").Dispose()
  Push-Button "Cancelar"
  Wait-Until "a janela voltar à Ponte" { $words = @(Get-Words); $words -ccontains "Juntar computador" -and $words -cnotcontains "Cancelar" }
  Wait-Terminal "O outro computador parou" | Out-Null
  Test-NothingJoined
  Write-Host "join-windows: desistir a meio volta à Ponte, e o Linux fica a saber."

  Start-Joining
  $wrong = $script:theirs.Substring(0, 5) + ((([int]$script:theirs.Substring(5)) + 1) % 10)
  if ($wrong -eq $script:mine) { $wrong = $script:theirs.Substring(0, 5) + ((([int]$script:theirs.Substring(5)) + 2) % 10) }
  Send-Numbers $wrong
  Wait-Until "a janela dizer que os números não são iguais" { Test-Words { $_.Contains("Os números não são iguais") } }
  Test-Steps "feito", "feito", "falhou", "por fazer"
  (Save-Window "join-2-wrong").Dispose()
  Test-NothingJoined
  Test-Steps "feito", "feito", "falhou", "por fazer"
  Write-Host "join-windows: com um número errado, a animação para nos números, e nada fica junto."
  Push-Button "Fechar"

  Invoke-Terminal "hello says no" | Out-Null
  Start-Joining
  Send-Numbers $script:theirs
  Wait-Until "a janela dizer que a pessoa não confirmou" { Test-Words { $_.Contains("Você não confirmou") } }
  Test-Steps "feito", "feito", "feito", "falhou"
  (Save-Window "join-3-not-confirmed").Dispose()
  Test-NothingJoined
  Write-Host "join-windows: sem o sim da pessoa, a animação para na ponte, e nada fica junto."
  Invoke-Terminal "hello says yes" | Out-Null

  Start-Joining "Tentar de novo"
  Send-Numbers $script:theirs
  Wait-Until "a janela dizer que estão ligados" { Test-Words { $_.Contains("Os dois estão ligados") } }
  Test-Steps "feito", "feito", "feito", "feito"
  Wait-Terminal "Os dois computadores estão juntos." | Out-Null
  Wait-Terminal "Eles agem sem pedir confirmação" | Out-Null
  Invoke-Terminal "types s" | Out-Null
  Wait-Terminal "A Bridge pode aceitar sozinha os avisos do Claude Code?" | Out-Null
  Invoke-Terminal "types s" | Out-Null
  Wait-Terminal "como serviço do seu usuário?" | Out-Null
  Invoke-Terminal "types n" | Out-Null
  Wait-Terminal "✓ A Bridge está aberta" | Out-Null
  Wait-Until "a janela dizer como o Linux se chama" { Test-Words { $_.Contains("linux-so-terminal") } }
  (Save-Window "join-4-joined").Dispose()
  Write-Host "join-windows: com os dois números e o sim, os dois ficam ligados, e a janela diz o nome do Linux."

  Push-Button "Ver na Ponte"
  Push-Button "Perfil"
  Set-Edit "Apelido" $nickname
  [System.Windows.Forms.SendKeys]::SendWait("{ENTER}")
  (Save-Window "join-5-nickname").Dispose()
  Close-Bridge
  $app = Open-Bridge
  Push-Button "Perfil"
  Wait-Until "o apelido ficar depois de fechar e abrir" { $now = Find-Edit "Apelido"; $null -ne $now -and $now.Value.Current.Value -ceq $nickname }
  Push-Button "Ponte"
  Wait-Until "o Linux continuar na Ponte" { Test-Words { $_.Contains("linux-so-terminal") } }
  Clear-OtherWindows $app.Id
  (Save-Window "join-6-again").Dispose()
  Start-Sleep -Seconds 75
  if ((Invoke-Terminal "knows").Contains($nickname)) { throw "o Linux entrou só por código e não manda, e mesmo assim recebeu o apelido da pessoa." }
  Write-Host "join-windows: o apelido mudado na janela fica depois de fechar e abrir, e não vai para o Linux, que entrou só por código."
  Write-Host "join-windows: pelos botões da Bridge verdadeira e por um terminal Linux verdadeiro, desistir, errar e recusar não juntam, e acertar junta. As chaves do Windows Hello são respondidas pela prova."
}
catch {
  $why = $_
  try { (Save-Window "join-failed").Dispose() } catch { Write-Host "sem imagem da falha: $($_.Exception.Message)" }
  foreach ($log in "$PSScriptRoot\bridge-join-stderr.txt", "$profileFolder\AppData\Local\Bridge\Logs\bridge.log") {
    if (Test-Path -LiteralPath $log) { Write-Host "--- $log"; Get-Content -LiteralPath $log -Encoding UTF8 -Tail 60 | Write-Host }
  }
  throw $why
}
finally {
  Get-Process -Name "bridge", "bridge-host", "bridge-host-real" -ErrorAction SilentlyContinue | Where-Object { "$($_.Path)".StartsWith($PSScriptRoot, [System.StringComparison]::OrdinalIgnoreCase) } | Stop-Process -Force -ErrorAction SilentlyContinue
  [System.IO.File]::WriteAllText($keysHome, $keysHomeBefore)
}
