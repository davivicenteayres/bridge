$ErrorActionPreference = "Stop"
$text = Get-Content -Raw scripts/smoke-tauri.ps1
$from = $text.IndexOf('foreach ($place in @(100, 0, 100, 50, 0, 50)) {')
$to = $text.IndexOf('$kept = (Find-Kind $folders $path $edit)', $from)
if ($from -lt 0 -or $to -lt 0) { throw "bloco nao encontrado" }
$loop = [scriptblock]::Create($text.Substring($from, $to - $from))
$folders = 0; $path = "Caminho da pasta"; $edit = 0; $same = -1
$script:moves = @(); $script:at = 388.0; $script:bad = $false
$spots = @{ 0 = 1094.0; 50 = -83.0; 100 = -1259.0 }
function Find-Kind {
  foreach ($move in @($script:moves)) { if ([DateTime]::UtcNow -ge $move.When) { $script:at = $move.To } }
  $script:moves = @($script:moves | Where-Object { [DateTime]::UtcNow -lt $_.When })
  @{ Current = @{ BoundingRectangle = @{ Y = $script:at } } }
}
function Try-Roll($name, $waits, $jumps, $expect) {
  $script:at = 388.0; $script:moves = @()
  $roll = [pscustomobject]@{ Waits = $waits; Jumps = $jumps }
  $roll | Add-Member ScriptMethod SetScrollPercent {
    param($across, $down)
    $now = [DateTime]::UtcNow
    $old = $script:at
    $script:moves = @()
    if ($this.Waits -ge 0) { $script:moves += @{ When = $now.AddMilliseconds($this.Waits); To = $spots[[int]$down] } }
    foreach ($jump in $this.Jumps) { $script:moves += @{ When = $now.AddMilliseconds($jump.At); To = $(if ($jump.Back) { $old } else { 500.0 }) } }
  }
  $said = "passou"
  try { . $loop 6>$null } catch { $said = $_.Exception.Message }
  $fits = if ($expect) { $said -like "*$expect*" } else { $said -eq "passou" }
  Write-Host "$(if ($fits) { 'CERTO' } else { 'ERRADO' }) | $name | $said"
  if (-not $fits) { $script:bad = $true }
}
Try-Roll "rola logo" 0 @() ""
Try-Roll "rola 400 ms depois" 400 @() ""
Try-Roll "salta 300 ms depois de rolar" 0 @(@{ At = 300 }) "saltou sozinha"
Try-Roll "rola tarde e salta 300 ms depois" 400 @(@{ At = 700 }) "saltou sozinha"
Try-Roll "volta ao lugar antigo 300 ms depois" 0 @(@{ At = 300; Back = $true }) "saltou sozinha"
Try-Roll "volta ao lugar antigo antes da primeira leitura" 0 @(@{ At = 20; Back = $true }) "devia rolar"
Try-Roll "nunca rola" -1 @() "devia rolar"
if ($script:bad) { exit 1 }
