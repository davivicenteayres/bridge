param(
  [string]$Installer = "",
  [string]$Installed = "",
  [string]$Ruler = (Join-Path (Split-Path $PSScriptRoot -Parent) "scripts\regua-windows.json")
)
$ErrorActionPreference = "Stop"
. (Join-Path $PSScriptRoot "ruler.ps1")
$root = Split-Path $PSScriptRoot -Parent
$rule = Read-Ruler $Ruler
$factor = [double]$rule.fator

if (-not $Installer) {
  $folder = Join-Path $root "tauri\target\installer"
  $found = @(Get-ChildItem -LiteralPath $folder -Filter "*-setup.exe" -File -ErrorAction SilentlyContinue)
  if ($found.Count -ne 1) { throw "esperava um instalador (*-setup.exe) em $folder e achei $($found.Count). Rode antes o scripts/pack-installer.sh." }
  $Installer = $found[0].FullName
}
$installerBytes = [double](Get-Item -LiteralPath $Installer).Length

$placed = $false
if (-not $Installed) {
  $Installed = Join-Path ([System.IO.Path]::GetTempPath()) "bridge-size-$PID"
  $setup = Start-Process -FilePath $Installer -ArgumentList "/S", "/D=$Installed" -PassThru -Wait
  $placed = $true
  if ($setup.ExitCode -ne 0) { throw "o instalador ($Installer) saiu com $($setup.ExitCode)." }
  if (-not (Test-Path -LiteralPath (Join-Path $Installed "bridge.exe"))) { throw "o instalador não pôs o bridge.exe em $Installed." }
}

$over = $false
function Test-Size([string]$What, [double]$Got, $Base) {
  $mib = ($Got / 1MB).ToString("0.00", $script:invariant)
  if ($null -eq $Base) {
    Write-Output "${What}: $(Format-Number $Got) bytes ($mib MiB), e a régua não tem a base dele. Ponha a base no scripts/regua-windows.json, com o motivo no PR."
    $script:over = $true
    return
  }
  $cap = [Math]::Floor((Get-RulerCap ([double]$Base) $factor 0))
  Write-Output "${What}: $(Format-Number $Got) bytes ($mib MiB), teto de $(Format-Number $cap) bytes (a base $(Format-Number ([double]$Base)) ×$(Format-Number $factor))."
  if ($Got -gt $cap) {
    Write-Output (Format-Over $What $Got $cap "bytes")
    $script:over = $true
  }
}

try {
  $installedBytes = [double](@(Get-ChildItem -LiteralPath $Installed -Recurse -File) | Measure-Object -Property Length -Sum).Sum
  Test-Size "o instalador" $installerBytes $rule.tamanho.instaladorBytes
  Test-Size "a pasta instalada" $installedBytes $rule.tamanho.pastaInstaladaBytes
}
finally {
  if ($placed) {
    foreach ($process in @(Get-Process -Name "bridge" -ErrorAction SilentlyContinue)) {
      if ("$($process.Path)".StartsWith($Installed, [System.StringComparison]::OrdinalIgnoreCase)) { & taskkill /PID $process.Id /T /F | Out-Null }
    }
    Remove-Item -LiteralPath $Installed -Recurse -Force -ErrorAction SilentlyContinue
  }
}
if ($over) { exit 1 }
exit 0
