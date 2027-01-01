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

function Assert-WindowsKnowsTheApp {
  $asks = '[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] | Out-Null; [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier("com.kiwiinit.bridge").Setting.ToString()'
  $encoded = [Convert]::ToBase64String([System.Text.Encoding]::Unicode.GetBytes($asks))
  $listed = @(Get-StartApps | Where-Object { $_.AppID -eq "com.kiwiinit.bridge" })
  if ($listed.Count -ne 1) { throw "instalada, a Bridge devia estar uma vez no menu Iniciar com o nome que as notificações usam, e está $($listed.Count)." }
  $setting = (& powershell.exe -NoProfile -EncodedCommand $encoded | Out-String).Trim()
  if ($setting -ne "Enabled") { throw "instalada, o Windows devia deixar a Bridge notificar, e diz '$setting'." }
  Write-Output "o Windows conhece a Bridge instalada e deixa-a notificar."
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
