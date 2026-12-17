$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
$exe = Join-Path $root "tauri\target\release\bridge.exe"
if (-not (Test-Path -LiteralPath $exe)) {
  throw "não achei $exe. Monte antes: cd tauri; bun run tauri build --bundles nsis"
}
$out = Join-Path ([System.IO.Path]::GetTempPath()) "bridge-console-window-$PID.txt"

function Get-HelperAnswer([string[]]$Arguments) {
  $helper = Start-Process -FilePath $exe -ArgumentList $Arguments -Wait -PassThru -NoNewWindow -RedirectStandardOutput $out
  $said = if (Test-Path -LiteralPath $out) { "$(Get-Content -LiteralPath $out -Raw)".Trim() } else { "" }
  return [pscustomobject]@{ Code = $helper.ExitCode; Said = $said }
}

$cmd = Start-Process -FilePath "cmd.exe" -ArgumentList "/d", "/k", "echo Bridge" -PassThru
try {
  $answer = $null
  for ($i = 0; $i -lt 50; $i++) {
    Start-Sleep -Milliseconds 200
    $answer = Get-HelperAnswer @("--console-window", "$($cmd.Id)")
    if ($answer.Said -match '^window -?\d+$') { break }
  }
  if ($answer.Code -ne 0 -or $answer.Said -notmatch '^window -?\d+$') {
    throw "o ajudante devia dar a janela do cmd (pid $($cmd.Id)), e disse '$($answer.Said)' (saída $($answer.Code))."
  }
  Write-Output "console-window: o cmd com janela deu '$($answer.Said)'."

  $done = Start-Process -FilePath "cmd.exe" -ArgumentList "/d", "/c", "exit" -PassThru -Wait -WindowStyle Hidden
  $gone = Get-HelperAnswer @("--console-window", "$($done.Id)")
  if ($gone.Code -ne 0 -or $gone.Said -match '^window') {
    throw "um processo que já fechou não devia dar janela, e o ajudante disse '$($gone.Said)' (saída $($gone.Code))."
  }
  Write-Output "console-window: um processo que já fechou deu '$($gone.Said)'."

  $odd = Get-HelperAnswer @("--console-window", "12;calc")
  if ($odd.Code -ne 2 -or $odd.Said -ne "") {
    throw "um pid que não é número devia sair com 2 sem dizer nada, e saiu com $($odd.Code) dizendo '$($odd.Said)'."
  }
  Write-Output "console-window: um pid que não é número sai com 2."
}
finally {
  Stop-Process -Id $cmd.Id -Force -ErrorAction SilentlyContinue
  Remove-Item -LiteralPath $out -ErrorAction SilentlyContinue
}
