$ErrorActionPreference = "Stop"
$exe = Join-Path (Split-Path $PSScriptRoot -Parent) "tauri\target\release\bridge.exe"
if (-not (Test-Path -LiteralPath $exe)) { throw "não achei $exe" }
Add-Type -Namespace ConsoleOf -Name Native -MemberDefinition @'
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassName(IntPtr window, System.Text.StringBuilder name, int size);
'@

function Get-ConsoleAnswer([string]$id) {
  $clock = [System.Diagnostics.Stopwatch]::StartNew()
  $asked = Start-Process -FilePath $exe -ArgumentList @("--console-of", $id) -PassThru
  $held = $asked.Handle
  if (-not $asked.WaitForExit(10000)) {
    $asked.Kill()
    throw "a Bridge não respondeu em 10 s, com o identificador $held"
  }
  [pscustomobject]@{ Window = $asked.ExitCode; Took = $clock.ElapsedMilliseconds }
}

$consoles = @()
try {
  foreach ($one in 1..2) { $consoles += Start-Process -FilePath "cmd.exe" -ArgumentList @("/d", "/c", "ping -n 60 127.0.0.1") -PassThru }
  $seen = @()
  foreach ($console in $consoles) {
    $class = ""
    $answer = $null
    foreach ($try in 1..40) {
      $answer = Get-ConsoleAnswer $console.Id
      $name = New-Object System.Text.StringBuilder 128
      [void][ConsoleOf.Native]::GetClassName([IntPtr]$answer.Window, $name, 128)
      $class = $name.ToString()
      if ($class) { break }
      Start-Sleep -Milliseconds 250
    }
    "consola $($console.Id): janela $($answer.Window), $class, em $($answer.Took) ms"
    if ($class -notin @("ConsoleWindowClass", "PseudoConsoleWindow")) { throw "a resposta não é a janela de uma consola" }
    if ($answer.Took -gt 3000) { throw "demorou mais do que os 3 s que a Bridge espera" }
    $seen += $answer.Window
  }
  if ($seen[0] -eq $seen[1]) { throw "as duas consolas deram a mesma janela" }
  $nobody = Get-ConsoleAnswer "4294967294"
  if ($nobody.Window -ne 0) { throw "respondeu $($nobody.Window) a um processo que não existe" }
  $left = @(Get-Process -Name "bridge" -ErrorAction Ignore)
  if ($left.Count -ne 0) { throw "ficou uma Bridge aberta: $($left.Id -join ', ')" }
  "test-console-of: a Bridge disse a janela de cada consola, e fechou"
} finally {
  foreach ($console in $consoles) { & taskkill.exe /PID $console.Id /T /F 2>&1 | Out-Null }
  $global:LASTEXITCODE = 0
}
