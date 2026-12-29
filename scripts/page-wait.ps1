function Get-AppLog([System.Diagnostics.Process]$app, [bool]$inDemo = $true) {
  if ($inDemo) { return Join-Path ([System.IO.Path]::GetTempPath()) "bridge-demo-$($app.Id)\Logs\bridge.log" }
  return Join-Path $env:LOCALAPPDATA "Bridge\Logs\bridge.log"
}

function Get-LinesSince([string]$file, [datetime]$since) {
  if (-not (Test-Path -LiteralPath $file)) { return @() }
  $from = [DateTimeOffset]::new($since.ToUniversalTime())
  $lines = @(Get-Content -LiteralPath $file -Encoding UTF8)
  $first = -1
  for ($i = 0; $i -lt $lines.Count -and $first -lt 0; $i++) {
    $stamp = [DateTimeOffset]::MinValue
    $ok = [DateTimeOffset]::TryParse(([string]$lines[$i] -split ' ', 2)[0], [System.Globalization.CultureInfo]::InvariantCulture, [System.Globalization.DateTimeStyles]::AssumeUniversal, [ref]$stamp)
    if ($ok -and $stamp -ge $from) { $first = $i }
  }
  if ($first -lt 0) { return @() }
  return @($lines | Select-Object -Skip $first)
}

function Get-PageStory([datetime]$since, [string]$file) {
  $lines = @(Get-LinesSince $file $since)
  if ($lines.Count -eq 0) { return "o bridge.log desta abertura ($file) não tem nenhuma linha: nem a subida do app chegou ao log." }
  $asks = @($lines | Where-Object { $_.Contains("a janela pediu o endere") }).Count
  $gaveUp = @($lines | Where-Object { $_.Contains("carregar nem depois de") }).Count -gt 0
  $kick = if ($gaveUp) { "o vigia desistiu depois de $asks pedido(s) do endereço do app: a página do app não começou a carregar, e a janela devia dizer que a Bridge não abriu a tela" } elseif ($asks -gt 0) { "a Bridge pediu o endereço do app de novo ($asks vez(es); a página não tinha começado em 10 s)" } else { "a Bridge não pediu o endereço do app de novo" }
  $tail = @($lines | Select-Object -Last 25)
  return "$kick. O fim do bridge.log desta abertura ($file):`n$($tail -join "`n")"
}

function Test-OnScreen($offscreen, $box, $frame) {
  if ($offscreen -isnot [bool] -or $box -isnot [System.Windows.Rect] -or $frame -isnot [System.Windows.Rect]) { return $false }
  if ($offscreen -or $box.IsEmpty -or $frame.IsEmpty -or $box.Width -le 0 -or $box.Height -le 0) { return $false }
  return $box.Left -ge $frame.Left - 1 -and $box.Top -ge $frame.Top - 1 -and $box.Right -le $frame.Right + 1 -and $box.Bottom -le $frame.Bottom + 1
}

function Test-ClearOfFade($box, $panel, [double]$fade) {
  if ($box -isnot [System.Windows.Rect] -or $panel -isnot [System.Windows.Rect]) { return $false }
  if ($box.IsEmpty -or $panel.IsEmpty -or $box.Width -le 0 -or $box.Height -le 0) { return $false }
  return $box.Top -ge $panel.Top + $fade - 1 -and $box.Bottom -le $panel.Bottom - $fade + 1
}

function Wait-Page([System.Diagnostics.Process]$app, [scriptblock]$ready, [string]$what, [bool]$inDemo = $true, [switch]$Visible) {
  $clock = [System.Diagnostics.Stopwatch]::StartNew()
  $texts = @()
  $firstAnswer = $null
  $onFirstRead = $false
  $reads = 0
  $done = $false
  while ($true) {
    if ($app.HasExited) { Stop-Exited $app "$what, o app fechou sozinho" }
    $app.Refresh()
    if ($app.MainWindowTitle -eq "Bridge") {
      $texts = @(Read-Window $app.MainWindowHandle -Visible:$Visible)
      $reads++
      if ($null -eq $firstAnswer -and $texts.Count -gt 0) {
        $firstAnswer = [math]::Round(((Get-Date) - $app.StartTime).TotalSeconds, 1)
        $onFirstRead = $reads -eq 1
      }
    }
    $done = [bool](& $ready $texts)
    if ($done -or $clock.Elapsed.TotalSeconds -ge $LoadSeconds) { break }
    Start-Sleep -Milliseconds 500
  }
  return [pscustomobject]@{
    App         = $app
    Log         = Get-AppLog $app $inDemo
    Texts       = $texts
    Ready       = $done
    FirstAnswer = $firstAnswer
    OnFirstRead = $onFirstRead
    Waited      = [math]::Round($clock.Elapsed.TotalSeconds, 1)
  }
}

function Fail-Page($page, [string]$message) {
  throw "$message`na página: $(Explain-Page $page)`n$(Get-PageStory $page.App.StartTime $page.Log)"
}
