param([string]$Marker, [string]$Mode, [string]$Yes)
[Console]::OutputEncoding = [Text.Encoding]::UTF8
[Console]::TreatControlCAsInput = $true
$arrow = [string][char]0x276F
$sel = 'no'
$open = $false
$stops = 0
$bounced = $false
$moved = [DateTime]::MinValue
function Row([string]$which, [int]$number, [string]$text) {
  $mark = '  '
  if ($sel -eq $which) { $mark = "$arrow " }
  if ($Mode -eq 'numbered') { $mark = "$mark$number. " }
  [Console]::Out.Write(" $mark$text`r`n")
}
function Draw {
  [Console]::Out.Write("$([char]27)[H$([char]27)[2J")
  Row 'no' 1 'No, exit'
  Row 'yes' 2 $Yes
}
Draw
if ($Mode -eq 'lag') { Start-Sleep -Milliseconds 2500 }
while ($true) {
  if (-not [Console]::KeyAvailable) {
    Start-Sleep -Milliseconds 50
    if (-not $open -and -not $bounced -and ($Mode -eq 'once' -or $Mode -eq 'lag') -and $sel -eq 'yes' -and ([DateTime]::UtcNow - $moved).TotalMilliseconds -gt 300) {
      $bounced = $true
      $sel = 'no'
      Draw
    }
    continue
  }
  $key = [Console]::ReadKey($true)
  if ($key.Key -eq 'DownArrow') {
    if (-not $open -and $Mode -ne 'stuck') {
      if ($sel -eq 'no') { $sel = 'yes' } else { $sel = 'no' }
      $moved = [DateTime]::UtcNow
      Draw
    }
  } elseif ($key.Key -eq 'Enter') {
    if ($open) { continue }
    if ($sel -ne 'yes') { exit 1 }
    [IO.File]::WriteAllText($Marker, 'yes')
    $open = $true
    [Console]::Out.Write("$([char]27)[H$([char]27)[2J")
    if ($Mode -eq 'chain') {
      [Console]::Out.Write(" $arrow No, exit`r`n   Yes, I trust this folder`r`n")
    } else {
      [Console]::Out.Write("$arrow Try `"refactor`"`r`n")
    }
  } elseif ($key.Key -eq 'C' -and ($key.Modifiers -band [ConsoleModifiers]::Control)) {
    $stops++
    if ($stops -ge 2) { exit 0 }
  }
}
