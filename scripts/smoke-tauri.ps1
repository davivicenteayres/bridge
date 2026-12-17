param([int]$Seconds = 10, [switch]$Demo, [switch]$Tray)
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
$exe = Join-Path $root "tauri\target\release\bridge.exe"
$shots = Join-Path $root "tauri\target\smoke"
$sha = if ($env:SMOKE_SHA) { $env:SMOKE_SHA } else { (& git -C $root rev-parse HEAD) }
if ($sha -cnotmatch '^[0-9a-f]{7,40}$') { throw "SMOKE_SHA devia ser um sha do git, e é '$sha'." }
$sha = $sha.Substring(0, 7)
if (-not (Test-Path -LiteralPath $exe)) {
  throw "não achei $exe. Monte antes: cd tauri; bun run tauri build --bundles nsis"
}
if (Test-Path -LiteralPath $shots) { Remove-Item -LiteralPath $shots -Recurse -Force }
New-Item -ItemType Directory -Force -Path $shots | Out-Null
Add-Type -AssemblyName System.Windows.Forms, System.Drawing, UIAutomationClient, UIAutomationTypes

function Save-Screen([string]$path) {
  $bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $bitmap = New-Object System.Drawing.Bitmap $bounds.Width, $bounds.Height
  $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
  $graphics.CopyFromScreen($bounds.Location, [System.Drawing.Point]::Empty, $bounds.Size)
  $bitmap.Save($path, [System.Drawing.Imaging.ImageFormat]::Png)
  $graphics.Dispose()
  $bitmap.Dispose()
}

function Read-Window([IntPtr]$handle) {
  $window = [System.Windows.Automation.AutomationElement]::FromHandle($handle)
  $all = $window.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
  return @($all | ForEach-Object { $_.Current.Name } | Where-Object { $_ })
}

$app = if ($Demo) { Start-Process -FilePath $exe -ArgumentList "--demo" -PassThru } else { Start-Process -FilePath $exe -PassThru }
try {
  for ($i = 1; $i -le $Seconds; $i++) {
    Start-Sleep -Seconds 1
    if ($app.HasExited) { throw "o app fechou sozinho em $i s (saída $($app.ExitCode))." }
  }
  $app.Refresh()
  if ($app.MainWindowTitle -ne "Bridge") {
    throw "a janela devia se chamar 'Bridge' e se chama '$($app.MainWindowTitle)'."
  }
  $wanted = "Voc$([char]0xEA) est$([char]0xE1) no Windows."
  $session = "side-project-b1"
  $footer = "Mac $([char]0xB7) conectado"
  $demoWord = "Demonstra$([char]0xE7)$([char]0xE3)o"
  $texts = @()
  for ($i = 0; $i -lt 20 -and ($texts -notcontains $wanted -or ($Demo -and ($texts -notcontains $session -or $texts -notcontains $footer))); $i++) {
    Start-Sleep -Milliseconds 500
    $texts = Read-Window $app.MainWindowHandle
  }
  Save-Screen (Join-Path $shots "bridge-windows-$sha.png")
  if ($texts -notcontains "Agentes") { throw "a janela não abriu na aba 'Agentes'. O que ela diz: $($texts -join ' | ')" }
  if ($texts -notcontains $wanted) { throw "a janela não diz '$wanted'. O que ela diz: $($texts -join ' | ')" }
  if ($Demo -and $texts -notcontains $session) { throw "na demonstração, a aba Agentes devia mostrar a sessão '$session'. O que ela diz: $($texts -join ' | ')" }
  if ($Demo -and $texts -notcontains $demoWord) { throw "na demonstração, o rodapé devia dizer '$demoWord'. O que a janela diz: $($texts -join ' | ')" }
  if ($Demo -and $texts -notcontains $footer) { throw "na demonstração, o rodapé devia dizer '$footer' (o elo de exemplo está ligado). O que a janela diz: $($texts -join ' | ')" }
  $left = Join-Path ([System.IO.Path]::GetTempPath()) "bridge-demo-$($app.Id)"
  if ($Demo -and -not (Test-Path -LiteralPath $left)) { throw "na demonstração, a pasta $left devia existir com o app aberto." }
  if (-not $app.CloseMainWindow()) { throw "o app não recebeu o pedido de fechar." }
  if (-not $app.WaitForExit(5000)) { throw "o app (pid $($app.Id)) não fechou em 5 s depois do pedido." }
  if ($Demo -and (Test-Path -LiteralPath $left)) { throw "a demonstração fechou e deixou a pasta $left pra trás." }
  Write-Output "a Bridge em Tauri abriu, ficou de pé $Seconds s, disse '$wanted' e fechou (pid $($app.Id))."
}
finally {
  if (-not $app.HasExited) { & taskkill /PID $app.Id /T /F | Out-Null }
}

if ($Demo) {
  foreach ($section in @("bridge", "presets", "requests", "history", "settings")) {
    $tab = Start-Process -FilePath $exe -ArgumentList "--demo", "--section", $section -PassThru
    try {
      Start-Sleep -Seconds 6
      if ($tab.HasExited) { throw "na demonstração, o app fechou sozinho na aba '$section' (saída $($tab.ExitCode))." }
      Save-Screen (Join-Path $shots "bridge-windows-$section-$sha.png")
    }
    finally {
      if (-not $tab.HasExited) { & taskkill /PID $tab.Id /T /F | Out-Null }
    }
  }
  $sheet = Start-Process -FilePath $exe -ArgumentList "--demo", "--section", "agents", "--demo-new-session" -PassThru
  try {
    $title = "Nova sess$([char]0xE3)o no Windows"
    $texts = @()
    for ($i = 0; $i -lt 30 -and $texts -notcontains $title; $i++) {
      Start-Sleep -Milliseconds 500
      if ($sheet.HasExited) { throw "com --demo-new-session, o app fechou sozinho (saída $($sheet.ExitCode))." }
      $sheet.Refresh()
      if ($sheet.MainWindowHandle -ne [IntPtr]::Zero) { $texts = Read-Window $sheet.MainWindowHandle }
    }
    Save-Screen (Join-Path $shots "bridge-windows-new-session-$sha.png")
    if ($texts -notcontains $title) { throw "com --demo-new-session, a aba Agentes devia abrir a folha '$title'. O que ela diz: $($texts -join ' | ')" }
  }
  finally {
    if (-not $sheet.HasExited) { & taskkill /PID $sheet.Id /T /F | Out-Null }
  }
  $card = Start-Process -FilePath $exe -ArgumentList "--demo", "--demo-approval", "--section", "bridge" -PassThru
  try {
    Start-Sleep -Seconds 6
    if ($card.HasExited) { throw "na demonstração, o app fechou sozinho com o cartão de aprovação (saída $($card.ExitCode))." }
    $approve = "Aprovar com o Windows Hello"
    $said = @()
    for ($i = 0; $i -lt 20 -and $said -notcontains $approve; $i++) {
      $card.Refresh()
      $said = Read-Window $card.MainWindowHandle
      if ($said -notcontains $approve) { Start-Sleep -Milliseconds 500 }
    }
    Save-Screen (Join-Path $shots "bridge-windows-approval-$sha.png")
    if ($said -notcontains $approve -or $said -notcontains "Desligar tudo no Mac") {
      throw "com --demo-approval, a janela devia mostrar o cartão 'Desligar tudo no Mac' com '$approve'. O que ela diz: $($said -join ' | ')"
    }
  }
  finally {
    if (-not $card.HasExited) { & taskkill /PID $card.Id /T /F | Out-Null }
  }
  $first = Start-Process -FilePath $exe -ArgumentList "--demo", "--demo-ask", "--section", "agents" -PassThru
  try {
    Start-Sleep -Seconds 6
    if ($first.HasExited) { throw "na demonstração, o app fechou sozinho com a pergunta da primeira abertura (saída $($first.ExitCode))." }
    $question = "A Bridge pode aceitar sozinha os avisos do Claude Code?"
    $said = @()
    for ($i = 0; $i -lt 20 -and $said -notcontains $question; $i++) {
      $first.Refresh()
      $said = Read-Window $first.MainWindowHandle
      if ($said -notcontains $question) { Start-Sleep -Milliseconds 500 }
    }
    Save-Screen (Join-Path $shots "bridge-windows-ask-$sha.png")
    if ($said -notcontains $question) {
      throw "com --demo-ask, a janela devia mostrar a pergunta '$question'. O que ela diz: $($said -join ' | ')"
    }
  }
  finally {
    if (-not $first.HasExited) { & taskkill /PID $first.Id /T /F | Out-Null }
  }
  $sheet = Start-Process -FilePath $exe -ArgumentList "--demo", "--demo-start", "--section", "agents" -PassThru
  try {
    Start-Sleep -Seconds 6
    if ($sheet.HasExited) { throw "na demonstração, o app fechou sozinho com a folha Nova sessão no Mac (saída $($sheet.ExitCode))." }
    $title = "Nova sessão no Mac"
    $said = @()
    for ($i = 0; $i -lt 20 -and $said -notcontains $title; $i++) {
      $sheet.Refresh()
      $said = Read-Window $sheet.MainWindowHandle
      if ($said -notcontains $title) { Start-Sleep -Milliseconds 500 }
    }
    Save-Screen (Join-Path $shots "bridge-windows-start-$sha.png")
    if ($said -notcontains $title) {
      throw "com --demo-start, a janela devia mostrar a folha '$title'. O que ela diz: $($said -join ' | ')"
    }
  }
  finally {
    if (-not $sheet.HasExited) { & taskkill /PID $sheet.Id /T /F | Out-Null }
  }
  $looked = Start-Process -FilePath $exe -ArgumentList "--demo", "--section", "agents" -PassThru
  try {
    Start-Sleep -Seconds 6
    if ($looked.HasExited) { throw "na demonstração, o app fechou sozinho antes do Atualizar (saída $($looked.ExitCode))." }
    $looked.Refresh()
    $window = [System.Windows.Automation.AutomationElement]::FromHandle($looked.MainWindowHandle)
    $named = New-Object System.Windows.Automation.PropertyCondition ([System.Windows.Automation.AutomationElement]::NameProperty), "Atualizar"
    $button = $null
    for ($i = 0; $i -lt 20 -and $null -eq $button; $i++) {
      $button = $window.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $named)
      if ($null -eq $button) { Start-Sleep -Milliseconds 500 }
    }
    if ($null -eq $button) { throw "a janela não tem o botão 'Atualizar'. O que ela diz: $((Read-Window $looked.MainWindowHandle) -join ' | ')" }
    $button.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
    $back = $false
    for ($i = 0; $i -lt 20 -and -not $back; $i++) {
      Start-Sleep -Milliseconds 250
      $back = $button.Current.IsEnabled
    }
    $said = Read-Window $looked.MainWindowHandle
    Save-Screen (Join-Path $shots "bridge-windows-refresh-$sha.png")
    if (-not $back) { throw "depois do clique, o 'Atualizar' devia voltar a ficar ligado em 5 s." }
    $macSession = "web-server-exp"
    $unlinked = "As sess$([char]0xF5)es do Mac aparecem aqui quando as duas Bridges estiverem ligadas."
    if ($said -notcontains $session -or $said -notcontains $macSession -or $said -contains $unlinked) {
      throw "depois do Atualizar, a aba Agentes devia seguir com '$session' no Windows e '$macSession' no Mac. O que ela diz: $($said -join ' | ')"
    }
  }
  finally {
    if (-not $looked.HasExited) { & taskkill /PID $looked.Id /T /F | Out-Null }
  }
  $wrong = Start-Process -FilePath $exe -ArgumentList "--demo", "--section", "ponte" -PassThru
  if (-not $wrong.WaitForExit(15000)) {
    & taskkill /PID $wrong.Id /T /F | Out-Null
    throw "um --section desconhecido devia fechar o app na hora, e ele ficou aberto."
  }
  if ($wrong.ExitCode -eq 0) { throw "um --section desconhecido devia sair com erro, e saiu com 0." }
  Write-Output "tirei um print de cada aba da demonstração, da folha Nova sessão, do cartão de aprovação, da pergunta da primeira abertura, da folha Nova sessão no Mac e da aba Agentes depois do Atualizar em $shots, e um --section desconhecido sai com erro."
}

if ($Demo) {
  $settings = Join-Path $env:APPDATA "KiwiBridge\settings.json"
  $madeSettings = -not (Test-Path -LiteralPath $settings)
  if ($madeSettings) {
    New-Item -ItemType Directory -Force -Path (Split-Path $settings -Parent) | Out-Null
    Set-Content -LiteralPath $settings -Value '{"aceitaAvisos":false}' -Encoding utf8NoBOM
  }
  $real = Start-Process -FilePath $exe -PassThru
  try {
    Start-Sleep -Seconds $Seconds
    if ($real.HasExited) { throw "fora da demonstração, o app fechou sozinho (saída $($real.ExitCode))." }
    $real.Refresh()
    $texts = @()
    for ($i = 0; $i -lt 20 -and $texts -notcontains $wanted; $i++) {
      Start-Sleep -Milliseconds 500
      $texts = Read-Window $real.MainWindowHandle
    }
    Save-Screen (Join-Path $shots "bridge-windows-real-$sha.png")
    if ($texts -notcontains $wanted) { throw "fora da demonstração, a janela não diz '$wanted'. O que ela diz: $($texts -join ' | ')" }
    if ($texts -contains $demoWord) { throw "fora da demonstração, o rodapé não devia dizer '$demoWord'. O que a janela diz: $($texts -join ' | ')" }
    Write-Output "fora da demonstração, o rodapé não diz '$demoWord'."
  }
  finally {
    if (-not $real.HasExited) { & taskkill /PID $real.Id /T /F | Out-Null }
    if ($madeSettings) { Remove-Item -LiteralPath $settings -Force -ErrorAction SilentlyContinue }
  }
}

if ($Tray) {
  Add-Type -Namespace Smoke -Name Win32 -MemberDefinition '[DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hWnd);'
  $log = Join-Path $env:LOCALAPPDATA "Bridge\Logs\bridge.log"
  function Count-Log([string]$needle, [string]$file = $log) {
    if (-not (Test-Path -LiteralPath $file)) { return 0 }
    return @(Get-Content -LiteralPath $file -Encoding UTF8 | Where-Object { $_.Contains($needle) }).Count
  }
  function Wait-Log([string]$needle, [int]$before, [string]$what, [string]$file = $log) {
    for ($i = 0; $i -lt 40 -and (Count-Log $needle $file) -le $before; $i++) { Start-Sleep -Milliseconds 500 }
    if ((Count-Log $needle $file) -le $before) { throw "$what O log ($file) não ganhou a linha com '$needle'." }
  }
  $stopped = Count-Log "parou: a janela"
  $back = Count-Log "voltou: a janela"
  $open = Start-Process -FilePath $exe -PassThru
  try {
    Start-Sleep -Seconds 8
    if ($open.HasExited) { throw "a Bridge de verdade fechou sozinha (saída $($open.ExitCode))." }
    $open.Refresh()
    if ($open.MainWindowTitle -ne "Bridge") { throw "a Bridge de verdade devia abrir com a janela 'Bridge' e mostra '$($open.MainWindowTitle)'." }
    $window = $open.MainWindowHandle
    if (-not [Smoke.Win32]::IsWindowVisible($window)) { throw "a janela da Bridge de verdade devia estar à vista antes de fechar." }
    if (-not $open.CloseMainWindow()) { throw "a Bridge de verdade não recebeu o pedido de fechar a janela." }
    Start-Sleep -Seconds 3
    $open.Refresh()
    if ($open.HasExited) { throw "fechar a janela fechou a Bridge (saída $($open.ExitCode)); ela devia seguir na bandeja." }
    if ([Smoke.Win32]::IsWindowVisible($window)) { throw "fechar a janela devia esconder a janela, e ela segue à vista." }
    if ($open.MainWindowTitle -eq "Bridge") { throw "fechar a janela devia esconder a janela, e ainda há uma janela 'Bridge' à vista." }
    Wait-Log "parou: a janela" $stopped "com a janela na bandeja, a página devia saber que está escondida e parar."
    $again = Start-Process -FilePath $exe -PassThru
    try {
      if (-not $again.WaitForExit(15000)) { throw "aberta de novo com a Bridge na bandeja, a segunda (pid $($again.Id)) devia sair logo e segue de pé." }
      if ($again.ExitCode -ne 0) { throw "aberta de novo com a Bridge na bandeja, a segunda saiu com $($again.ExitCode)." }
    }
    finally {
      if (-not $again.HasExited) { & taskkill /PID $again.Id /T /F | Out-Null }
    }
    for ($i = 0; $i -lt 10 -and -not [Smoke.Win32]::IsWindowVisible($window); $i++) { Start-Sleep -Milliseconds 500 }
    $bridges = @(Get-Process -Name "bridge" -ErrorAction SilentlyContinue)
    if ($bridges.Count -ne 1 -or $bridges[0].Id -ne $open.Id) { throw "aberta de novo, devia haver uma Bridge só (pid $($open.Id)), e há $($bridges.Count): $(($bridges | ForEach-Object { $_.Id }) -join ', ')." }
    if ($open.HasExited) { throw "abrir de novo fechou a Bridge que estava na bandeja (saída $($open.ExitCode))." }
    if (-not [Smoke.Win32]::IsWindowVisible($window)) { throw "abrir de novo devia trazer a janela da Bridge de volta, e ela segue escondida." }
    Wait-Log "voltou: a janela" $back "com a janela de volta, a página devia saber que está à vista."
  }
  finally {
    if (-not $open.HasExited) { & taskkill /PID $open.Id /T /F | Out-Null }
    if (-not $open.WaitForExit(10000)) { throw "a Bridge de verdade (pid $($open.Id)) não fechou em 10 s." }
  }
  $stopped = Count-Log "parou: a janela"
  $hidden = Start-Process -FilePath $exe -ArgumentList "--na-bandeja" -PassThru
  try {
    Start-Sleep -Seconds 8
    if ($hidden.HasExited) { throw "aberta com --na-bandeja, a Bridge fechou sozinha (saída $($hidden.ExitCode))." }
    $hidden.Refresh()
    if ($hidden.MainWindowTitle -eq "Bridge") { throw "aberta com --na-bandeja, a Bridge devia começar sem janela, e a janela 'Bridge' está à vista." }
    Wait-Log "parou: a janela" $stopped "aberta com --na-bandeja, a página devia começar parada."
  }
  finally {
    if (-not $hidden.HasExited) { & taskkill /PID $hidden.Id /T /F | Out-Null }
  }
  $asked = Start-Process -FilePath $exe -ArgumentList "--demo", "--na-bandeja", "--demo-approval" -PassThru
  $askedFolder = Join-Path ([System.IO.Path]::GetTempPath()) "bridge-demo-$($asked.Id)"
  $askedLog = Join-Path $askedFolder "Logs\bridge.log"
  try {
    Wait-Log "parou: a janela" 0 "aberta na bandeja, a demonstração devia começar com a página parada." $askedLog
    if ($asked.HasExited) { throw "a demonstração aberta na bandeja fechou sozinha (saída $($asked.ExitCode))." }
    $approve = "Aprovar com o Windows Hello"
    $said = @()
    for ($i = 0; $i -lt 60 -and $said -notcontains $approve; $i++) {
      Start-Sleep -Milliseconds 500
      $asked.Refresh()
      if ($asked.MainWindowTitle -eq "Bridge") { $said = Read-Window $asked.MainWindowHandle }
    }
    Save-Screen (Join-Path $shots "bridge-windows-tray-approval-$sha.png")
    if ($asked.MainWindowTitle -ne "Bridge") { throw "com um pedido do Windows Hello e a Bridge na bandeja, a janela devia vir à vista, e não veio." }
    if (-not [Smoke.Win32]::IsWindowVisible($asked.MainWindowHandle)) { throw "com um pedido do Windows Hello e a Bridge na bandeja, a janela devia estar à vista." }
    if ($said -notcontains $approve -or $said -notcontains "Desligar tudo no Mac") {
      throw "com a Bridge na bandeja, o pedido devia trazer a janela com o cartão 'Desligar tudo no Mac' e '$approve'. O que ela diz: $($said -join ' | ')"
    }
    Wait-Log "voltou: a janela" 0 "com o cartão na tela, a página devia saber que voltou." $askedLog
  }
  finally {
    if (-not $asked.HasExited) { & taskkill /PID $asked.Id /T /F | Out-Null }
    $asked.WaitForExit(10000) | Out-Null
    if (Test-Path -LiteralPath $askedFolder) { Remove-Item -LiteralPath $askedFolder -Recurse -Force -ErrorAction SilentlyContinue }
  }
  Write-Output "na bandeja: fechar a janela esconde e a Bridge segue de pé, abrir de novo traz a mesma janela de volta sem subir outra Bridge, a página para com a janela escondida e volta com ela, com --na-bandeja ela começa sem janela e parada, e um pedido do Windows Hello traz a janela da bandeja com o cartão."
}

