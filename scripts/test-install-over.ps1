param([string]$Installer = "")
$ErrorActionPreference = "Stop"
if ($env:GITHUB_ACTIONS -ne "true") { throw "instala a Bridge nesta conta do Windows: só corre no CI." }
$root = Split-Path $PSScriptRoot -Parent
if (-not $Installer) {
  $folder = Join-Path $root "tauri\target\installer"
  $found = @(Get-ChildItem -LiteralPath $folder -Filter "*-setup.exe" -File -ErrorAction SilentlyContinue)
  if ($found.Count -ne 1) { throw "esperava um instalador em $folder e achei $($found.Count)." }
  $Installer = $found[0].FullName
}
$place = Join-Path ([System.IO.Path]::GetTempPath()) "bridge-over-$PID"
$app = Join-Path $place "bridge.exe"
$besides = Join-Path $place "bridge-host.exe"

function Install-Bridge([string]$what) {
  $setup = Start-Process -FilePath $Installer -ArgumentList "/S", "/D=$place" -PassThru
  $null = $setup.Handle
  if (-not $setup.WaitForExit(120000)) { & taskkill /PID $setup.Id /T /F | Out-Null; throw "$what, o instalador não acabou em 2 min." }
  if ($setup.ExitCode -ne 0) { throw "$what, o instalador saiu com $($setup.ExitCode)." }
  foreach ($file in @($app, $besides)) {
    if (-not (Test-Path -LiteralPath $file)) { throw "$what, faltou $file." }
  }
}

$notifies = @'
$ErrorActionPreference = "Stop"
$app = "com.kiwiinit.bridge"
[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] | Out-Null
[Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom, ContentType = WindowsRuntime] | Out-Null
$page = New-Object Windows.Data.Xml.Dom.XmlDocument
$page.LoadXml("<toast><visual><binding template='ToastGeneric'><text>Bridge</text></binding></visual></toast>")
$notifier = [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier($app)
$notifier.Show((New-Object Windows.UI.Notifications.ToastNotification $page))
$history = [Windows.UI.Notifications.ToastNotificationManager]::History
$kept = 0
foreach ($try in 1..50) {
  Start-Sleep -Milliseconds 200
  $kept = @($history.GetHistory($app)).Count
  if ($kept -gt 0) { break }
}
"$kept $($notifier.Setting)"
$history.Clear($app)
'@

function Assert-WindowsKnowsTheApp {
  $menu = [Environment]::GetFolderPath("Programs")
  $links = @(Get-ChildItem -LiteralPath $menu -Filter "Bridge.lnk" -Recurse -File)
  if ($links.Count -ne 1) { throw "instalada, a Bridge devia ter um atalho no menu Iniciar, e tem $($links.Count)." }
  $shell = New-Object -ComObject Shell.Application
  $named = $shell.Namespace($links[0].DirectoryName).ParseName($links[0].Name).ExtendedProperty("System.AppUserModel.ID")
  if ($named -ne "com.kiwiinit.bridge") { throw "o atalho da Bridge devia levar o nome que as notificações usam, e leva '$named'." }
  $clock = [System.Diagnostics.Stopwatch]::StartNew()
  while (-not @(Get-StartApps | Where-Object { $_.AppID -eq $named })) {
    if ($clock.Elapsed.TotalSeconds -gt 60) { throw "em 1 min, o menu Iniciar não listou a Bridge instalada." }
    Start-Sleep -Milliseconds 500
  }
  $listed = [math]::Round($clock.Elapsed.TotalSeconds, 1)
  $encoded = [Convert]::ToBase64String([System.Text.Encoding]::Unicode.GetBytes($notifies))
  $said = (& powershell.exe -NoProfile -NonInteractive -OutputFormat Text -EncodedCommand $encoded 2>&1 | Out-String).Trim()
  if ($said -ne "1 Enabled") { throw "instalada, a Bridge devia conseguir notificar (1 Enabled), e o Windows disse: $said" }
  Write-Output "o atalho leva o nome da Bridge, o menu Iniciar listou-a em $listed s, e uma notificação com esse nome chegou."
}

function Open-InTheTray([string]$what) {
  $opened = Start-Process -FilePath $app -ArgumentList "--na-bandeja" -PassThru
  $null = $opened.Handle
  Start-Sleep -Seconds 8
  if ($opened.HasExited) { throw "$what, a Bridge saiu sozinha com $($opened.ExitCode)." }
  $opened.Refresh()
  if ($opened.MainWindowTitle -eq "Bridge") { throw "$what, a Bridge devia ficar só na bandeja, e a janela está à vista." }
  return $opened
}

$open = @()
try {
  Install-Bridge "na primeira vez"
  $hashes = @($app, $besides) | ForEach-Object { (Get-FileHash -LiteralPath $_).Hash }
  Assert-WindowsKnowsTheApp
  $old = Open-InTheTray "aberta a primeira vez"
  $open += $old
  Add-Content -LiteralPath $besides -Value "velho" -Encoding ascii
  Install-Bridge "por cima da Bridge aberta na bandeja"
  if (-not $old.WaitForExit(10000)) { throw "instalada por cima, a Bridge antiga continuou aberta." }
  $after = @($app, $besides) | ForEach-Object { (Get-FileHash -LiteralPath $_).Hash }
  if (($after -join " ") -ne ($hashes -join " ")) { throw "instalada por cima, ficaram arquivos antigos na pasta." }
  $open += Open-InTheTray "aberta depois de instalar por cima"
  Write-Output "instalada por cima da Bridge aberta na bandeja: a antiga fechou, os dois programas foram trocados, e a nova abre na bandeja sem janela."
}
finally {
  foreach ($one in $open) {
    if (-not $one.HasExited) { & taskkill /PID $one.Id /T /F | Out-Null }
    $one.WaitForExit(10000) | Out-Null
  }
  Remove-Item -LiteralPath $place -Recurse -Force -ErrorAction SilentlyContinue
}
exit 0
