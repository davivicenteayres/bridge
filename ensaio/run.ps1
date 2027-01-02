param([string]$Mode, [int]$Minutes, [string]$Claude, [string]$Out)
$ErrorActionPreference = "Stop"
if ($env:GITHUB_ACTIONS -ne "true") { throw "só corre no CI." }
$root = Split-Path $PSScriptRoot -Parent
New-Item -ItemType Directory -Force -Path $Out | Out-Null
$Out = (Resolve-Path $Out).Path
$policy = "HKLM:\Software\Policies\Microsoft\Edge\WebView2\AdditionalBrowserArguments"
New-Item -Path $policy -Force | Out-Null
New-ItemProperty -Path $policy -Name "bridge.exe" -Value "--remote-debugging-port=9333" -Force | Out-Null
$weights = Start-Process pwsh -ArgumentList "-File", "$PSScriptRoot\weights.ps1", "-Out", "$Out\weights.tsv" -PassThru -WindowStyle Hidden
$program = Join-Path $env:USERPROFILE ".local\bin\claude.exe"
if ($Mode -eq "dia") {
  $look = Start-Process node -ArgumentList "$PSScriptRoot\look.mjs", $Out, $Mode, $Minutes, $program -PassThru -NoNewWindow
  & "$root\scripts\day-windows.ps1" -Claude $Claude -Shots $Out -Minutes ($Minutes + 2) -MaxMB 900 -MaxGrowth 9
  return
}
. "$root\scripts\windows-clear.ps1"
. "$root\scripts\window-hands.ps1"
$LoadSeconds = 60; $Shots = $Out
$place = Join-Path $env:LOCALAPPDATA "Bridge"; $data = Join-Path $env:APPDATA "KiwiBridge"
New-Item -ItemType Directory -Force -Path $data, (Split-Path $program -Parent), "$env:RUNNER_TEMP\casa" | Out-Null
Copy-Item -LiteralPath $Claude -Destination $program
Copy-Item -LiteralPath "$root\Tests\shared\kept\core\settings\1.json" -Destination "$data\settings.json"
$env:KB_FAKE_CLAUDE_HOME = "$env:RUNNER_TEMP\casa"; $env:KB_FAKE_CLAUDE_LIVES = "1"; $env:BRIDGE_LANGUAGE = "pt"
$setup = @(Get-ChildItem "$root\tauri\target\installer" -Filter "*-setup.exe" -Recurse)[0]
Start-Process $setup.FullName -ArgumentList "/S" -Wait
if ($Mode -ne "sem-ler") { foreach ($n in 1..6) { & $program --bg --name "b-$n" "começo" | Out-Null } }
$app = Start-Process "$place\bridge.exe" -PassThru; $null = $app.Handle
$look = Start-Process node -ArgumentList "$PSScriptRoot\look.mjs", $Out, $Mode, $Minutes, $program -PassThru -NoNewWindow
$null = $look.Handle; $reads = 0
while (-not $look.HasExited) {
  if ($Mode -eq "so-lida") { foreach ($i in 1..12) { $null = @(Get-Words).Count; $reads++; Start-Sleep -Milliseconds 300 }; Start-Sleep -Seconds 30 }
  else { Start-Sleep -Seconds 5 }
}
Write-Host "leituras: $reads, saída $($look.ExitCode)"
if ($Mode -ne "so-lida") { }
(Save-Window "fim").Dispose()
Stop-Process -Id $weights.Id -Force
if ($look.ExitCode -ne 0) { throw "a prova parou." }
