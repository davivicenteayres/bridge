function Get-LineStamp([string]$Line) {
  $stamp = [DateTimeOffset]::MinValue
  $first = ($Line -split " ", 2)[0]
  $styles = [System.Globalization.DateTimeStyles]::AssumeUniversal
  if ([DateTimeOffset]::TryParse($first, [System.Globalization.CultureInfo]::InvariantCulture, $styles, [ref]$stamp)) { return $stamp }
  return [DateTimeOffset]::MinValue
}

function Find-WindowLine([string[]]$Lines, [int]$ProcessId, [DateTimeOffset]$Since) {
  $start = -1
  for ($k = 0; $k -lt $Lines.Count; $k++) {
    if ($Lines[$k].Contains("abriu (pid $ProcessId).") -and (Get-LineStamp $Lines[$k]) -ge $Since) { $start = $k }
  }
  if ($start -lt 0) { return $null }
  for ($k = $start + 1; $k -lt $Lines.Count; $k++) {
    if ($Lines[$k].Contains("A janela foi criada ")) { return $Lines[$k] }
  }
  return $null
}

function Assert-Glass([System.Diagnostics.Process]$App, [string]$Glass, [int]$WaitSeconds = 30) {
  $label = if ($Glass -eq "mica") { "Mica" } else { "Acrylic" }
  $log = Join-Path ([System.IO.Path]::GetTempPath()) "bridge-demo-$($App.Id)\Logs\bridge.log"
  $since = ([DateTimeOffset]$App.StartTime.ToUniversalTime()).AddSeconds(-2)
  $text = $null
  for ($i = 0; $i -lt $WaitSeconds * 2 -and $null -eq $text; $i++) {
    if (Test-Path -LiteralPath $log) {
      $text = Find-WindowLine @(Get-Content -LiteralPath $log -Encoding utf8) $App.Id $since
    }
    if ($null -eq $text) {
      if ($App.HasExited) { throw "com --demo-glass $Glass, a demonstração fechou antes de criar a janela (saída $($App.ExitCode))." }
      Start-Sleep -Milliseconds 500
    }
  }
  if ($null -eq $text) { throw "com --demo-glass $Glass, o log ($log) não ganhou, depois do 'abriu (pid $($App.Id))' desta abertura, a linha 'A janela foi criada' em $WaitSeconds s: não dá pra saber se o vidro ligou." }
  if (-not $text.Contains("($label).")) {
    throw "com --demo-glass $Glass, a janela não pegou o $label neste Windows, e a medida não vale como $($label): '$text'. O vidro desliga quando o Windows não tem o efeito (build antes do 22000 pro Mica, efeitos de transparência desligados ou o registro ilegível)."
  }
  return $text
}
