param([int]$Seconds = 10, [switch]$Demo)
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
  $wrong = Start-Process -FilePath $exe -ArgumentList "--demo", "--section", "ponte" -PassThru
  if (-not $wrong.WaitForExit(15000)) {
    & taskkill /PID $wrong.Id /T /F | Out-Null
    throw "um --section desconhecido devia fechar o app na hora, e ele ficou aberto."
  }
  if ($wrong.ExitCode -eq 0) { throw "um --section desconhecido devia sair com erro, e saiu com 0." }
  Write-Output "tirei um print de cada aba da demonstração e do cartão de aprovação e da pergunta da primeira abertura em $shots, e um --section desconhecido sai com erro."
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
