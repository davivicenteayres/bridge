param(
  [int]$WaitSeconds = 120,
  [ValidateSet("", "mica", "acrylic")]
  [string]$Glass = "",
  [switch]$TurnOnMotion,
  [switch]$WarmUp,
  [switch]$Spring
)
$ErrorActionPreference = "Stop"
. (Join-Path $PSScriptRoot "glass-line.ps1")
$root = Split-Path $PSScriptRoot -Parent
$exe = Join-Path $root "tauri\target\release\bridge.exe"
$out = if ($WarmUp) { Join-Path $root "tauri\target\trace-warm" } elseif ($Spring) { Join-Path $root "tauri\target\trace\mola" } elseif ($Glass) { Join-Path $root "tauri\target\trace\$Glass" } else { Join-Path $root "tauri\target\trace" }
if (-not (Test-Path -LiteralPath $exe)) {
  throw "não achei $exe. Monte antes: cd tauri; bun run tauri build --bundles nsis --config src-tauri/installer.conf.json (depois do scripts/stage-host.sh)"
}
if (Test-Path -LiteralPath $out) { Remove-Item -LiteralPath $out -Recurse -Force }
New-Item -ItemType Directory -Force -Path $out | Out-Null

$motionWas = $null
$dragWas = $null
if ($TurnOnMotion -and $env:GITHUB_ACTIONS -ne "true") {
  throw "o -TurnOnMotion muda as animações do Windows e só roda no CI (GITHUB_ACTIONS). Rode sem ele: com menos movimento, o trace só anota."
}
$app = $null
$log = $null
Add-Type -Namespace Trace -Name Hand -MemberDefinition @'
[StructLayout(LayoutKind.Sequential)] public struct Box { public int Left, Top, Right, Bottom; }
[DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr window, out Box box);
[StructLayout(LayoutKind.Sequential)] public struct Spot { public int X, Y; }
[DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr window);
[DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(Spot spot);
[DllImport("user32.dll")] public static extern IntPtr GetAncestor(IntPtr window, uint which);
[DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
[DllImport("user32.dll")] public static extern void mouse_event(uint what, int x, int y, uint data, UIntPtr extra);
'@
function Move-ByHand($app) {
  $app.Refresh()
  $window = $app.MainWindowHandle
  $was = New-Object Trace.Hand+Box
  if (-not [Trace.Hand]::GetWindowRect($window, [ref]$was)) { throw "não achei a janela da Bridge para a arrastar." }
  [void][Trace.Hand]::SetForegroundWindow($window)
  $x = $was.Left + [int](($was.Right - $was.Left) * 0.2)
  $y = $was.Top + 24
  $far = 0
  [void][Trace.Hand]::SetCursorPos($x, $y)
  Start-Sleep -Milliseconds 300
  $spot = New-Object Trace.Hand+Spot
  $spot.X = $x
  $spot.Y = $y
  $under = [Trace.Hand]::GetAncestor([Trace.Hand]::WindowFromPoint($spot), 2)
  if ($under -ne $window) { throw "em $x,$y devia estar a janela da Bridge ($window), e está outra ($under)." }
  [Trace.Hand]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero)
  try {
    Start-Sleep -Milliseconds 400
    foreach ($step in (1..60) + (59..1)) {
      [void][Trace.Hand]::SetCursorPos($x + 2 * $step, $y + $step)
      Start-Sleep -Milliseconds 12
      if ($step -eq 60) {
        $now = New-Object Trace.Hand+Box
        [void][Trace.Hand]::GetWindowRect($window, [ref]$now)
        $far = $now.Left - $was.Left
      }
    }
  } finally {
    [Trace.Hand]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero)
  }
  if ($far -lt 80) { throw "arrastei a janela pela fila das abas de $x,$y, com a janela em $($was.Left),$($was.Top) a $($was.Right),$($was.Bottom), e ela andou $far px, e devia andar uns 120." }
  Write-Output "a janela andou $far px com o rato e voltou."
}
function Get-Tail {
  if ($log -and (Test-Path -LiteralPath $log)) { return (Get-Content -LiteralPath $log -Encoding UTF8 -Tail 25) -join "`n" }
  return "nem o log ($log) existe."
}

try {
  if ($TurnOnMotion) {
    Add-Type -Namespace Trace -Name Motion -MemberDefinition @'
[DllImport("user32.dll", EntryPoint = "SystemParametersInfoW", SetLastError = true)]
public static extern bool Read(uint action, uint param, ref int value, uint flags);
[DllImport("user32.dll", EntryPoint = "SystemParametersInfoW", SetLastError = true)]
public static extern bool Write(uint action, uint param, IntPtr value, uint flags);
'@
    $was = 0
    if (-not [Trace.Motion]::Read(0x1042, 0, [ref]$was, 0)) { throw "não consegui ler se as animações do Windows estão ligadas." }
    $motionWas = $was
    if (-not [Trace.Motion]::Write(0x1043, 0, [IntPtr]1, 3)) { throw "não consegui ligar as animações do Windows pro trace." }
    $now = 0
    [void][Trace.Motion]::Read(0x1042, 0, [ref]$now, 0)
    if ($now -eq 0) { throw "pedi pra ligar as animações do Windows e elas continuam desligadas." }
    $drag = 0
    if (-not [Trace.Motion]::Read(0x26, 0, [ref]$drag, 0)) { throw "não consegui ler se o Windows mostra a janela enquanto se arrasta." }
    $dragWas = $drag
    if (-not [Trace.Motion]::Write(0x25, 1, [IntPtr]::Zero, 2)) { throw "não consegui ligar a janela à vista durante o arrasto." }
    Write-Output "ao arrastar, o Windows mostrava $(if ($drag -ne 0) { 'a janela' } else { 'só o contorno' }); mostra a janela durante o trace."
    Write-Output "as animações do Windows estavam $(if ($was -ne 0) { 'ligadas' } else { 'desligadas' }); ficam ligadas durante o trace."
  }

  $arguments = @("--demo", "--demo-trace", "--demo-computer", "hubFive")
  # Sem -Glass, o trace mede a janela sem vidro: o padrão da Bridge é o Acrylic (T11254), então o "nenhum" vai dito.
  $arguments += @("--demo-glass", $(if ($Glass) { $Glass } else { "nenhum" }))
  if ($Spring) { $arguments += "--demo-spring" }
  $app = Start-Process -FilePath $exe -ArgumentList $arguments -PassThru
  $folder = Join-Path ([System.IO.Path]::GetTempPath()) "bridge-demo-$($app.Id)"
  $log = Join-Path $folder "Logs\bridge.log"
  if ($Glass) { Write-Output "vidro $($Glass): $(Assert-Glass $app $Glass)" }
  $found = $false
  $moved = $false
  for ($i = 0; $i -lt $WaitSeconds * 2 -and -not $found; $i++) {
    Start-Sleep -Milliseconds 500
    if ($app.HasExited) { throw "a demonstração fechou sozinha durante o trace (saída $($app.ExitCode)). O fim do log:`n$(Get-Tail)" }
    if (Test-Path -LiteralPath $log) {
      if (-not $moved -and (Select-String -LiteralPath $log -SimpleMatch "Fluidez pede a mão: " -Quiet)) { $moved = $true; Move-ByHand $app }
      $stopped = Select-String -LiteralPath $log -SimpleMatch "Fluidez parou: " | Select-Object -Last 1
      if ($stopped) { throw "o trace de fluidez não terminou. $($stopped.Line)`nO fim do log:`n$(Get-Tail)" }
      $found = Select-String -LiteralPath $log -SimpleMatch "Fluidez: " -Quiet
    }
  }
  if (-not $found) { throw "em $WaitSeconds s a página não escreveu a linha 'Fluidez:' no log. O fim dele:`n$(Get-Tail)" }
  if (-not $moved) { throw "o trace acabou sem pedir para arrastar a janela." }
  Copy-Item -LiteralPath $log -Destination (Join-Path $out "bridge.log")
  $sheets = @(Select-String -LiteralPath $log -SimpleMatch "As folhas abrem logo: " | ForEach-Object { $_.Line })
  if ($Spring -and $sheets.Count -gt 0) { throw "a mola foi pedida à força e a Bridge abriu as folhas logo: $($sheets[0])" }
  if ($TurnOnMotion -and -not $Spring -and $sheets.Count -ne 1) { throw "a máquina do CI não tem placa gráfica, e a Bridge devia dizer uma vez que abre as folhas logo. Disse $($sheets.Count)." }
  Select-String -LiteralPath $log -SimpleMatch "Guardar o tema levou" | ForEach-Object { Write-Output $_.Line }
  Push-Location (Join-Path $root "tauri")
  try {
    $judgeArgs = @((Join-Path $out "bridge.log"), (Join-Path $out "numeros.json"))
    if ($TurnOnMotion) { $judgeArgs += "--needs-motion" }
    if ($WarmUp) { $judgeArgs += "--warm-up" }
    if ($Spring) { $judgeArgs += "--spring" }
    $judgeArgs += @("--glass", $(if ($Glass) { $Glass } else { "nenhum" }))
    & bun trace/judge.ts @judgeArgs
    $code = $LASTEXITCODE
  } finally {
    Pop-Location
  }
  if ($code -ne 0) { throw "o trace de fluidez recusou a Bridge$(if ($Glass) { " com o vidro $Glass" }) (saída $code): o motivo está nas linhas acima." }
  $which = if ($Glass) { " com o vidro $Glass" } else { "" }
  if ($WarmUp) { Write-Output "o trace de aquecimento percorreu o roteiro inteiro. Os tempos dele não reprovam e estão no resumo do run." }
  elseif ($Spring) { Write-Output "o trace com a mola forçada escreveu os números. Não reprova por eles: a mola não foi medida numa placa gráfica." }
  else { Write-Output "o trace de fluidez passou$($which): a página mediu a si mesma na demonstração e escreveu os números no log. O numeros.json está em $out." }
} finally {
  if ($null -ne $app -and -not $app.HasExited) {
    & taskkill /PID $app.Id /T /F | Out-Null
    if (-not $app.WaitForExit(10000)) { throw "a demonstração $($app.Id) não fechou depois do taskkill." }
  }
  if ($null -ne $motionWas -and $motionWas -eq 0) {
    [void][Trace.Motion]::Write(0x1043, 0, [IntPtr]0, 3)
  }
  if ($null -ne $dragWas -and $dragWas -eq 0) {
    [void][Trace.Motion]::Write(0x25, 0, [IntPtr]::Zero, 2)
  }
}
