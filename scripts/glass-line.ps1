function Assert-Glass([System.Diagnostics.Process]$App, [string]$Glass, [int]$WaitSeconds = 30) {
  $label = if ($Glass -eq "mica") { "Mica" } else { "Acrylic" }
  $log = Join-Path ([System.IO.Path]::GetTempPath()) "bridge-demo-$($App.Id)\Logs\bridge.log"
  $line = $null
  for ($i = 0; $i -lt $WaitSeconds * 2 -and $null -eq $line; $i++) {
    if (Test-Path -LiteralPath $log) {
      $line = Select-String -LiteralPath $log -SimpleMatch "A janela foi criada " | Select-Object -Last 1
    }
    if ($null -eq $line) {
      if ($App.HasExited) { throw "com --demo-glass $Glass, a demonstração fechou antes de criar a janela (saída $($App.ExitCode))." }
      Start-Sleep -Milliseconds 500
    }
  }
  if ($null -eq $line) { throw "com --demo-glass $Glass, o log ($log) não ganhou a linha 'A janela foi criada' em $WaitSeconds s: não dá pra saber se o vidro ligou." }
  $text = $line.Line
  if (-not $text.Contains("($label).")) {
    throw "com --demo-glass $Glass, a janela não pegou o $label neste Windows, e a medida não vale como $($label): '$text'. O vidro desliga quando o Windows não tem o efeito (build antes do 22000 pro Mica, efeitos de transparência desligados ou o registro ilegível)."
  }
  return $text
}
