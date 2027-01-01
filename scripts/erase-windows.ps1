param([string]$Installer = "", [string]$Shots = "", [int]$LoadSeconds = 60)
$ErrorActionPreference = "Stop"
if ($env:GITHUB_ACTIONS -ne "true") { throw "erase-windows: cria um usuário, instala e apaga a Bridge de verdade, só corre no CI." }
Add-Type -AssemblyName System.Windows.Forms, System.Drawing, UIAutomationClient, UIAutomationTypes
$root = Split-Path $PSScriptRoot -Parent
$person = "kb-erase"
$homeOf = "$env:SystemDrive\Users\$person"
$data = "$homeOf\AppData\Roaming\KiwiBridge"
$place = "$homeOf\AppData\Local\Bridge"
$work = Join-Path $env:SystemDrive "kb-erase-work"
$sha = "$env:SMOKE_SHA".PadRight(7).Substring(0, 7).Trim()

if (-not $Installer) {
  $found = @(Get-ChildItem -LiteralPath (Join-Path $root "tauri\target\installer") -Filter "*-setup.exe" -File -Recurse)
  if ($found.Count -ne 1) { throw "erase-windows: esperava um instalador e achei $($found.Count)." }
  $Installer = $found[0].FullName
}
if (-not $Shots) { $Shots = Join-Path $root "tauri\target\erase" }
if (Test-Path -LiteralPath $homeOf) { throw "erase-windows: já há uma pasta $homeOf." }

function Save-Screen([string]$name) {
  $bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $bitmap = New-Object System.Drawing.Bitmap $bounds.Width, $bounds.Height
  $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
  $graphics.CopyFromScreen($bounds.Location, [System.Drawing.Point]::Empty, $bounds.Size)
  $graphics.Dispose()
  $bitmap.Save((Join-Path $Shots "bridge-windows-uninstall-$name-$sha.png"), [System.Drawing.Imaging.ImageFormat]::Png)
  $bitmap.Dispose()
}

function Start-AsPerson([string[]]$lines) {
  $file = Join-Path $work "run-$([guid]::NewGuid().ToString('N')).cmd"
  Set-Content -LiteralPath $file -Encoding ascii -Value (@(
      "@echo off",
      "set USERNAME=$person",
      "set BRIDGE_LANGUAGE=pt",
      "set USERPROFILE=$homeOf",
      "set HOMEPATH=\Users\$person",
      "set APPDATA=$homeOf\AppData\Roaming",
      "set LOCALAPPDATA=$homeOf\AppData\Local",
      "set TEMP=$homeOf\AppData\Local\Temp",
      "set TMP=$homeOf\AppData\Local\Temp"
    ) + $lines)
  $started = Start-Process -FilePath "$env:SystemRoot\System32\cmd.exe" -ArgumentList "/c", "`"$file`"" -WorkingDirectory $work -Credential $who -LoadUserProfile -WindowStyle Hidden -PassThru
  $null = $started.Handle
  return $started
}

function Invoke-AsPerson([string[]]$lines, [string]$what) {
  $started = Start-AsPerson $lines
  if (-not $started.WaitForExit(120000)) { throw "erase-windows: $what não acabou em 120 s." }
  if ($started.ExitCode -ne 0) { throw "erase-windows: $what saiu com $($started.ExitCode)." }
}

function Wait-Until([string]$what, [scriptblock]$ready) {
  $clock = [System.Diagnostics.Stopwatch]::StartNew()
  while ($clock.Elapsed.TotalSeconds -lt $LoadSeconds) {
    if (& $ready) { Write-Output "  ok  $what"; return }
    Start-Sleep -Milliseconds 300
  }
  Save-Screen "failed"
  throw "erase-windows: $what não aconteceu em $LoadSeconds s. À vista: $((@(Get-Seen) + @(Get-InApp) | ForEach-Object { $_.Said } | Where-Object { $_ }) -join ' | ')"
}

function Get-Seen {
  $all = [System.Windows.Automation.Condition]::TrueCondition
  $top = [System.Windows.Automation.AutomationElement]::RootElement.FindAll([System.Windows.Automation.TreeScope]::Children, $all)
  foreach ($window in $top) {
    try {
      if ($window.Current.ClassName -cne "#32770") { continue }
      foreach ($element in $window.FindAll([System.Windows.Automation.TreeScope]::Subtree, $all)) {
        [pscustomobject]@{ Element = $element; Said = $element.Current.Name; Kind = $element.Current.ControlType }
      }
    }
    catch [System.Windows.Automation.ElementNotAvailableException] { continue }
  }
}

function Test-Seen([string]$part) { return @(Get-Seen | Where-Object { "$($_.Said)".Contains($part) }).Count -gt 0 }

function Push-Button([string]$name) {
  Wait-Until "apertar '$name'" {
    $button = Get-Seen | Where-Object { $_.Kind -eq [System.Windows.Automation.ControlType]::Button -and "$($_.Said)".Replace("&", "") -ceq $name } | Select-Object -First 1
    if ($null -eq $button) { return $false }
    try {
      if (-not $button.Element.Current.IsEnabled) { return $false }
      $button.Element.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
      return $true
    }
    catch [System.Windows.Automation.ElementNotAvailableException] { return $false }
  }
}

function Install-Bridge {
  Invoke-AsPerson @("`"$work\setup.exe`" /S", "exit /b %errorlevel%") "instalar"
  if (-not (Test-Path -LiteralPath "$place\bridge-host.exe")) { throw "erase-windows: o instalador não pôs o bridge-host em $place." }
}

function Get-Data {
  if (-not (Test-Path -LiteralPath $data)) { return "" }
  return (Get-ChildItem -LiteralPath $data -Recurse -File -Force | Sort-Object FullName | ForEach-Object { $_.FullName.Substring($data.Length) + " " + (Get-FileHash -LiteralPath $_.FullName).Hash }) -join "`n"
}

function Get-Left { return @(Get-ChildItem -LiteralPath (Split-Path $data -Parent) -Force | Where-Object { $_.Name -like "KiwiBridge*" } | ForEach-Object { $_.Name }) }

function Get-App { return Get-Process -Name bridge -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne [IntPtr]::Zero } | Select-Object -First 1 }

function Get-InApp {
  $app = Get-App
  if ($null -eq $app) { return }
  try {
    $window = [System.Windows.Automation.AutomationElement]::FromHandle($app.MainWindowHandle)
    $all = $window.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
  }
  catch [System.Windows.Automation.ElementNotAvailableException] { return }
  foreach ($element in $all) {
    try { [pscustomobject]@{ Element = $element; Said = $element.Current.Name } }
    catch [System.Windows.Automation.ElementNotAvailableException] { continue }
  }
}

function Push-InApp([string]$name) {
  foreach ($one in @(Get-InApp | Where-Object { $_.Said -ceq $name })) {
    $press = $null
    try {
      if (-not $one.Element.Current.IsEnabled) { continue }
      if ($one.Element.TryGetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern, [ref]$press)) { $press.Toggle(); return $true }
      if ($one.Element.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern, [ref]$press)) { $press.Invoke(); return $true }
      if ($one.Element.TryGetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern, [ref]$press)) { $press.Select(); return $true }
    }
    catch [System.Windows.Automation.ElementNotAvailableException] { continue }
  }
  return $false
}

function Test-Language([string]$what, [string]$code, [string[]]$words) {
  $null = Start-AsPerson @("set BRIDGE_LANGUAGE=", "`"$place\bridge.exe`"")
  Wait-Until "$what, a Bridge fala $code" { @(Get-InApp | Where-Object { $words -ccontains $_.Said }).Count -gt 0 }
  $said = Get-Content -LiteralPath "$place\Logs\bridge.log" | Where-Object { $_ -match "BRIDGE_LANGUAGE=(\w+)" } | Select-Object -Last 1
  Assert-Same "$what, o log diz a língua" "True" "$("$said".EndsWith("BRIDGE_LANGUAGE=$code"))"
  Save-Screen "language-$code"
  Get-Process -Name bridge, bridge-host -ErrorAction SilentlyContinue | Stop-Process -Force
  Wait-Until "a Bridge da prova da língua fechar" { @(Get-Process -Name bridge, bridge-host -ErrorAction SilentlyContinue).Count -eq 0 }
}

function Test-OpensWithWindows {
  $asked = Start-AsPerson @("reg query HKCU\Software\Microsoft\Windows\CurrentVersion\Run /v Bridge > nul 2>&1", "exit /b %errorlevel%")
  if (-not $asked.WaitForExit(20000)) { throw "erase-windows: o reg não respondeu em 20 s." }
  return $asked.ExitCode -eq 0
}

function Assert-Same([string]$what, [string]$want, [string]$got) {
  if ($want -ceq $got) { Write-Output "  ok  $what"; return }
  throw "erase-windows: $what.`nDevia ser:`n$want`nE é:`n$got"
}

function Wait-Uninstalled { Wait-Until "os programas saíram" { -not (Test-Path -LiteralPath "$place\bridge.exe") -and -not (Test-Path -LiteralPath "$place\uninstall.exe") } }

try {
  New-Item -ItemType Directory -Force -Path $work, $Shots | Out-Null
  Copy-Item -LiteralPath $Installer -Destination "$work\setup.exe"
  $bytes = [byte[]]::new(24)
  [System.Security.Cryptography.RandomNumberGenerator]::Fill($bytes)
  $secret = ConvertTo-SecureString ("aA1!" + [Convert]::ToBase64String($bytes)) -AsPlainText -Force
  New-LocalUser -Name $person -Password $secret -AccountNeverExpires | Out-Null
  Add-LocalGroupMember -SID "S-1-5-32-545" -Member $person -ErrorAction SilentlyContinue
  & icacls $work /grant "${person}:(OI)(CI)M" /Q | Out-Null
  if ($LASTEXITCODE -ne 0) { throw "o icacls saiu com $LASTEXITCODE." }
  $who = [pscredential]::new("$env:COMPUTERNAME\$person", $secret)

  Write-Output "desinstalar sem marcar a caixa"
  Install-Bridge
  Invoke-AsPerson @("mkdir `"$data\sobras`" `"$place\Logs`"", "echo []> `"$data\presets.json`"", "echo {}> `"$data\sobras\uma.jsonl`"", "echo log> `"$place\Logs\bridge.log`"", "exit /b 0") "pôr dados inventados"
  $kept = Get-Data
  Invoke-AsPerson @("`"$place\uninstall.exe`" /S", "exit /b 0") "desinstalar"
  Wait-Uninstalled
  Assert-Same "os dados ficaram iguais" $kept (Get-Data)

  Write-Output "marcar a caixa com trabalho da pessoa guardado, com o Windows em inglês"
  Install-Bridge
  $null = Start-AsPerson @("`"$place\uninstall.exe`"")
  Wait-Until "o desinstalador mostra a caixa" { Test-Seen "Delete the application data" }
  $box = Get-Seen | Where-Object { "$($_.Said)".Contains("Delete the application data") } | Select-Object -First 1
  $box.Element.GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern).Toggle()
  Save-Screen "box"
  Push-Button "Uninstall"
  Wait-Until "diz que os dados ficaram" { Test-Seen "Bridge's data is still on this computer" }
  if (-not (Test-Seen "$data\sobras")) { throw "erase-windows: a recusa não diz onde está o trabalho." }
  Save-Screen "refused"
  Push-Button "OK"
  Wait-Uninstalled
  Assert-Same "os dados ficaram iguais" $kept (Get-Data)
  Push-Button "Close"

  Write-Output "marcar a caixa sem nada que prenda, com o instalador em português"
  Install-Bridge
  Invoke-AsPerson @("rmdir /s /q `"$data\sobras`"", "reg add HKCU\Software\kiwiinit\Bridge /v `"Installer Language`" /t REG_SZ /d 1046 /f > nul", "exit /b 0") "tirar o trabalho"
  $null = Start-AsPerson @("`"$place\uninstall.exe`"")
  Wait-Until "o desinstalador mostra a caixa" { Test-Seen "Remover dados do programa" }
  $box = Get-Seen | Where-Object { "$($_.Said)".Contains("Remover dados do programa") } | Select-Object -First 1
  $box.Element.GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern).Toggle()
  Push-Button "Desinstalar"
  Wait-Until "diz que apagou" { Test-Seen "foram apagados" }
  Save-Screen "erased"
  Push-Button "OK"
  Wait-Uninstalled
  Push-Button "Fechar"
  Assert-Same "não ficou pasta nenhuma de dados" "" ((Get-Left) -join " ")
  Assert-Same "os registos saíram" "False" "$(Test-Path -LiteralPath "$place\Logs")"

  Write-Output "a língua, sem ninguém a forçar, num Windows em inglês"
  Install-Bridge
  Assert-Same "começa sem dados nenhuns" "" (Get-Data)
  foreach ($time in @("primeira", "segunda")) { Test-Language "nova, na $time vez" "en" @("Skip", "Start", "No, let me decide each time", "Agents") }
  Invoke-AsPerson @("(echo {`"aceitaAvisos`":true})> `"$data\settings.json`"", "exit /b %errorlevel%") "deixar os ajustes de uma Bridge de antes"
  Test-Language "com dados de antes" "pt" @("Pular", "Começar", "Agentes")
  Invoke-AsPerson @("rmdir /s /q `"$data`"", "exit /b 0") "tirar os dados da prova da língua"

  Write-Output "apagar nos Ajustes, com a Bridge aberta"
  Install-Bridge
  $null = Start-AsPerson @("`"$place\bridge.exe`"")
  Wait-Until "a Bridge abrir" { $null -ne (Get-App) }
  Wait-Until "passar a primeira abertura" {
    $words = @(Get-InApp | ForEach-Object { $_.Said })
    foreach ($name in @("Pular", "Começar", "Pode começar", "Não, eu decido a cada vez")) {
      if ($words -ccontains $name) { $null = Push-InApp $name; return $false }
    }
    $words -ccontains "Agentes" -and $words -ccontains "Ajustes"
  }
  Wait-Until "abrir os Ajustes" { (Push-InApp "Ajustes") -and @(Get-InApp | Where-Object { $_.Said -ceq "Apagar…" }).Count -gt 0 }
  Wait-Until "apertar 'Abrir com o Windows'" { Push-InApp "Abrir com o Windows" }
  Wait-Until "ficar a abrir com o Windows" { Test-OpensWithWindows }
  Wait-Until "haver dados e um log" { (Test-Path -LiteralPath $data) -and (Test-Path -LiteralPath "$place\Logs\bridge.log") }
  Wait-Until "apertar 'Apagar…'" { Push-InApp "Apagar…" }
  Wait-Until "a pergunta" { @(Get-InApp | Where-Object { $_.Said -ceq "O que sai" }).Count -gt 0 }
  Save-Screen "app-ask"
  Wait-Until "apertar 'Apagar'" { Push-InApp "Apagar" }
  Wait-Until "diz que apagou" { Test-Seen "foram apagados" }
  Save-Screen "app-erased"
  Push-Button "OK"
  Wait-Until "a Bridge fechar sozinha" { @(Get-Process -Name bridge, bridge-host -ErrorAction SilentlyContinue).Count -eq 0 }
  Start-Sleep -Seconds 3
  Assert-Same "não ficou pasta nenhuma de dados" "" ((Get-Left) -join " ")
  Assert-Same "o log não voltou" "False" "$(Test-Path -LiteralPath "$place\Logs")"
  Assert-Same "já não abre com o Windows" "False" "$(Test-OpensWithWindows)"
  Assert-Same "o programa ficou" "True" "$(Test-Path -LiteralPath "$place\bridge.exe")"
}
finally {
  foreach ($process in @(Get-CimInstance Win32_Process -ErrorAction SilentlyContinue)) {
    if ("$($process.ExecutablePath)".StartsWith("$homeOf\", [System.StringComparison]::OrdinalIgnoreCase)) { Stop-Process -Id $process.ProcessId -Force -ErrorAction SilentlyContinue }
  }
  Remove-LocalUser -Name $person -ErrorAction SilentlyContinue
  Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction SilentlyContinue
}
Write-Output "erase-windows: desinstalar só apaga os dados quando a pessoa marca a caixa, nunca o trabalho dela, e apagar nos Ajustes não deixa nada."
