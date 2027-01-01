param([Parameter(Mandatory)][string]$Bin, [Parameter(Mandatory)][string]$Shots, [int]$LoadSeconds = 60)
$ErrorActionPreference = "Stop"
if ($env:GITHUB_ACTIONS -ne "true") { throw "cria um usuário, muda o hosts e confia num certificado de teste: só corre no CI." }
Add-Type -AssemblyName System.Windows.Forms, System.Drawing, UIAutomationClient, UIAutomationTypes
Add-Type -Namespace Login -Name Front -MemberDefinition @'
[DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
[DllImport("user32.dll")] public static extern bool ShowWindowAsync(IntPtr window, int how);
'@
. (Join-Path $PSScriptRoot "windows-clear.ps1")
$root = Split-Path $PSScriptRoot -Parent
$origin = "https://localhost:8443"
$photos = "127.0.0.2"
$person = "kb-person"
$shownName = "Pessoa de Teste"
$agent = "agente-daqui"
$colors = @([System.Drawing.Color]::FromArgb(255, 122, 0), [System.Drawing.Color]::FromArgb(0, 90, 255))
$work = Join-Path $env:SystemDrive "kb-login"
$hosts = Join-Path $env:SystemRoot "System32\drivers\etc\hosts"
$hostsBefore = [System.IO.File]::ReadAllBytes($hosts)
$edge = "HKLM:\SOFTWARE\Policies\Microsoft\Edge"
$started = @()
$trusted = $null
$app = $null

New-Item -ItemType Directory -Force -Path $work, $Shots, "$work\photo", "$work\app" | Out-Null
$Bin = (Resolve-Path -LiteralPath $Bin).Path
$Shots = (Resolve-Path -LiteralPath $Shots).Path

function Save-Window([string]$name) {
  $bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $bitmap = New-Object System.Drawing.Bitmap $bounds.Width, $bounds.Height
  $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
  $graphics.CopyFromScreen($bounds.Location, [System.Drawing.Point]::Empty, $bounds.Size)
  $graphics.Dispose()
  $bitmap.Save((Join-Path $Shots "$name.png"), [System.Drawing.Imaging.ImageFormat]::Png)
  return $bitmap
}

function Get-Elements {
  $app.Refresh()
  if ($app.HasExited) { throw "a Bridge fechou sozinha." }
  if ($app.MainWindowHandle -eq [IntPtr]::Zero) { return @() }
  $window = [System.Windows.Automation.AutomationElement]::FromHandle($app.MainWindowHandle)
  return @($window.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition))
}

function Get-Words {
  foreach ($element in @(Get-Elements)) {
    try {
      $element.Current.Name
      $value = $null
      if ($element.TryGetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern, [ref]$value)) { $value.Current.Value }
    }
    catch [System.Windows.Automation.ElementNotAvailableException] { continue }
  }
}

function Wait-Until([string]$what, [scriptblock]$ready) {
  $clock = [System.Diagnostics.Stopwatch]::StartNew()
  while ($clock.Elapsed.TotalSeconds -lt $LoadSeconds) {
    if (& $ready) { Write-Host "${what}: $([math]::Round($clock.Elapsed.TotalSeconds, 1)) s"; return }
    Start-Sleep -Milliseconds 500
  }
  $words = if ($null -eq $app) { "a Bridge ainda não abriu" } else { @(Get-Words | Where-Object { $_ }) -join " | " }
  throw "$what não aconteceu em $LoadSeconds s. O que a janela diz: $words"
}

function Push-Button([string]$name) {
  $script:pressed = $false
  Wait-Until "apertar '$name'" {
    foreach ($element in @(Get-Elements)) {
      $press = $null
      try {
        if ($element.Current.Name -cne $name -or -not $element.Current.IsEnabled) { continue }
        if ($element.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern, [ref]$press)) { $press.Invoke(); $script:pressed = $true; break }
        if ($element.TryGetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern, [ref]$press)) { $press.Select(); $script:pressed = $true; break }
      }
      catch [System.Windows.Automation.ElementNotAvailableException] { continue }
    }
    $script:pressed
  }
}

function Test-Enabled([string]$name) {
  foreach ($element in @(Get-Elements)) {
    try { if ($element.Current.Name -ceq $name -and $element.Current.IsEnabled) { return $true } }
    catch [System.Windows.Automation.ElementNotAvailableException] { continue }
  }
  return $false
}

function Open-Bridge {
  Start-Process -FilePath "$env:SystemRoot\System32\cmd.exe" -ArgumentList "/c", "`"$work\app\run.cmd`"" -WorkingDirectory "$work\app" -Credential $who -LoadUserProfile -WindowStyle Hidden
  $script:found = $null
  Wait-Until "a Bridge abrir" { $script:found = Get-Process -Name bridge -ErrorAction SilentlyContinue | Select-Object -First 1; $null -ne $script:found }
  $null = $script:found.Handle
  return $script:found
}

function Close-Bridge {
  Get-Process -Name bridge, bridge-host -ErrorAction SilentlyContinue | Stop-Process -Force
  Wait-Until "a Bridge fechar" { $null -eq (Get-Process -Name bridge, bridge-host -ErrorAction SilentlyContinue) }
}

function Open-Door {
  Start-Process -FilePath (Join-Path $Bin "caddy.exe") -ArgumentList "run", "--adapter", "caddyfile", "--config", "$work\Caddyfile" -PassThru -WindowStyle Hidden -RedirectStandardError "$work\door.log" -RedirectStandardOutput "$work\door-out.log"
}

function Test-Profile([string]$shot) {
  Push-Button "Perfil"
  Wait-Until "o nome da conta no Perfil" { @(Get-Words) -ccontains $shownName }
  Clear-OtherWindows $app.Id
  $script:counts = @(0, 0)
  Wait-Until "a foto da conta no Perfil" {
    $bitmap = Save-Window $shot
    $script:counts = @(Get-ColorCounts $bitmap)
    $bitmap.Dispose()
    $script:counts[0] -ge 40 -and $script:counts[1] -ge 40
  }
  Write-Host "a foto: $($script:counts[0]) e $($script:counts[1]) pontos das duas cores."
}

function Test-Agents([string]$shot) {
  Push-Button "Agentes"
  Wait-Until "o agente daqui" { @(Get-Words) -ccontains $agent }
  (Save-Window $shot).Dispose()
}

function Test-LastPage {
  foreach ($browser in @(Get-Process -Name msedge -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne [IntPtr]::Zero })) {
    (Save-Window "login-2-browser").Dispose()
    $named = [System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::NameProperty, "Pronto, você entrou.")
    $page = [System.Windows.Automation.AutomationElement]::FromHandle($browser.MainWindowHandle)
    if ($null -ne $page.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $named)) { return $true }
  }
  return $false
}

function Test-Answer([string]$address, [int]$status) {
  $said = & curl.exe -s --ssl-no-revoke -o NUL -w "%{http_code}" $address
  $global:LASTEXITCODE = 0
  return "$said" -eq "$status"
}

function Get-ColorCounts($bitmap) {
  $counts = @(0, 0)
  $box = [System.Windows.Automation.AutomationElement]::FromHandle($app.MainWindowHandle).Current.BoundingRectangle
  $right = [math]::Min($bitmap.Width, [int]$box.Right)
  $bottom = [math]::Min($bitmap.Height, [int]$box.Bottom)
  for ($x = [math]::Max(0, [int]$box.Left); $x -lt $right; $x += 2) {
    for ($y = [math]::Max(0, [int]$box.Top); $y -lt $bottom; $y += 2) {
      $seen = $bitmap.GetPixel($x, $y)
      for ($i = 0; $i -lt 2; $i++) {
        $want = $colors[$i]
        if ([math]::Abs($seen.R - $want.R) + [math]::Abs($seen.G - $want.G) + [math]::Abs($seen.B - $want.B) -le 24) { $counts[$i]++ }
      }
    }
  }
  return $counts
}

try {
  Copy-Item -LiteralPath (Join-Path $Bin "bridge.exe"), (Join-Path $Bin "bridge-host.exe"), (Join-Path $Bin "fake-claude.exe") -Destination "$work\app"
  $picture = New-Object System.Drawing.Bitmap 128, 128
  $paint = [System.Drawing.Graphics]::FromImage($picture)
  $paint.Clear($colors[0])
  $brush = New-Object System.Drawing.SolidBrush $colors[1]
  $paint.FillRectangle($brush, 64, 0, 64, 128)
  $paint.Dispose()
  $picture.Save("$work\photo\photo.png", [System.Drawing.Imaging.ImageFormat]::Png)
  $picture.Dispose()

  $env:KB_ORIGIN = $origin
  $env:KB_PORT = "8700"
  $env:XDG_DATA_HOME = "$work\caddy"
  $env:XDG_CONFIG_HOME = "$work\caddy"

  $avatars = @"

avatars.githubusercontent.com {
	bind $photos
	tls internal
	root * $($work.Replace('\', '/'))/photo
	rewrite * /photo.png
	file_server
}
"@
  $front = [System.IO.File]::ReadAllText((Join-Path $root "tauri\fake-accounts\Caddyfile"))
  [System.IO.File]::WriteAllText("$work\Caddyfile", ($front + $avatars).Replace("`r`n", "`n"))
  $door = Open-Door
  $started += $door
  $certificate = "$work\caddy\caddy\pki\authorities\local\root.crt"
  Wait-Until "o certificado de teste" { if ($door.HasExited) { throw "o Caddy saiu com $($door.ExitCode)." }; Test-Path -LiteralPath $certificate }
  $trusted = Import-Certificate -FilePath $certificate -CertStoreLocation Cert:\LocalMachine\Root
  [System.IO.File]::AppendAllText($hosts, "`r`n$photos avatars.githubusercontent.com`r`n")
  & ipconfig /flushdns | Out-Null
  Wait-Until "a foto da conta" { Test-Answer "https://avatars.githubusercontent.com/u/1?s=128" 200 }

  $asks = "$origin 8700 `"$shownName`" https://avatars.githubusercontent.com/u/1?v=4"
  $server = Start-Process -FilePath (Join-Path $Bin "fake-accounts.exe") -ArgumentList $asks -PassThru -RedirectStandardError "$work\server.log" -RedirectStandardOutput "$work\server-out.log"
  $started += $server
  Wait-Until "o servidor imitado" { if ($server.HasExited) { throw "o servidor imitado saiu com $($server.ExitCode)." }; Test-Answer "$origin/go/x" 400 }

  New-Item -Path $edge -Force | Out-Null
  New-ItemProperty -Path $edge -Name HideFirstRunExperience -Value 1 -PropertyType DWord -Force | Out-Null
  New-ItemProperty -Path $edge -Name DefaultBrowserSettingEnabled -Value 0 -PropertyType DWord -Force | Out-Null
  $bytes = [byte[]]::new(24)
  [System.Security.Cryptography.RandomNumberGenerator]::Fill($bytes)
  $secret = ConvertTo-SecureString ("aA1!" + [Convert]::ToBase64String($bytes)) -AsPlainText -Force
  New-LocalUser -Name $person -Password $secret -AccountNeverExpires | Out-Null
  Add-LocalGroupMember -SID "S-1-5-32-545" -Member $person -ErrorAction SilentlyContinue
  & icacls "$work\app" /grant "${person}:(OI)(CI)M" /Q | Out-Null
  if ($LASTEXITCODE -ne 0) { throw "o icacls saiu com $LASTEXITCODE." }
  $profileFolder = "$env:SystemDrive\Users\$person"
  Set-Content -LiteralPath "$work\app\run.cmd" -Encoding ascii -Value @(
    "@echo off",
    "set USERNAME=$person",
    "set USERPROFILE=$profileFolder",
    "set HOMEPATH=\Users\$person",
    "set APPDATA=$profileFolder\AppData\Roaming",
    "set LOCALAPPDATA=$profileFolder\AppData\Local",
    "set TEMP=$profileFolder\AppData\Local\Temp",
    "set TMP=$profileFolder\AppData\Local\Temp",
    "for %%v in (KB_ORIGIN KB_PORT XDG_DATA_HOME XDG_CONFIG_HOME) do set %%v=",
    "set BRIDGE_LANGUAGE=pt",
    "set KB_FAKE_CLAUDE_HOME=$profileFolder\fake-claude",
    "set KB_CLAUDE=$profileFolder\.local\bin\claude.exe",
    "if exist `"%KB_CLAUDE%`" goto open",
    "mkdir `"$profileFolder\.local\bin`" `"$profileFolder\fake-claude`"",
    "copy /y `"$work\app\fake-claude.exe`" `"%KB_CLAUDE%`" > nul",
    "(echo 2&echo 2)| `"%KB_CLAUDE%`" --settings {} > `"$work\app\claude.txt`" 2>&1",
    "`"%KB_CLAUDE%`" --bg --name $agent -- ensaio >> `"$work\app\claude.txt`" 2>&1",
    ":open",
    "`"$work\app\bridge.exe`" 2>> `"$work\app\bridge-stderr.txt`""
  )
  $who = [pscredential]::new("$env:COMPUTERNAME\$person", $secret)
  $app = Open-Bridge

  Wait-Until "a tela de login" { @(Get-Words) -ccontains "Entrar com GitHub" }
  (Save-Window "login-1-door").Dispose()
  Push-Button "Entrar com GitHub"
  Wait-Until "entrar, pelo navegador" { $words = @(Get-Words); $words -ccontains "Pular" -or $words -ccontains "Começar" }
  Wait-Until "a Bridge vir para a frente do navegador" { [Login.Front]::GetForegroundWindow() -eq $app.MainWindowHandle }
  (Save-Window "login-2-front").Dispose()
  $ours = $app.MainWindowHandle
  [Login.Front]::ShowWindowAsync($ours, 6) | Out-Null
  Start-Sleep -Milliseconds 1500
  Wait-Until "a página do fim do login" { Test-LastPage }
  [Login.Front]::ShowWindowAsync($ours, 9) | Out-Null
  Get-Process -Name msedge -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
  if (@(Get-Words) -ccontains "Pular") { Push-Button "Pular" }
  Push-Button "Começar"
  Push-Button "Não, eu decido a cada vez"
  Test-Profile "login-3-profile"
  Test-Agents "login-4-agents"
  Write-Host "login-windows: a Bridge verdadeira entra com um servidor imitado, e o Perfil mostra o nome e a foto da conta."

  Close-Bridge
  $app = Open-Bridge
  Test-Agents "login-5-again-agents"
  Test-Profile "login-6-again-profile"
  Write-Host "login-windows: a Bridge fecha e reabre sem nenhum computador juntado, e não esquece a conta."

  Close-Bridge
  $door.Kill()
  $door.WaitForExit()
  if (Test-Answer "$origin/go/x" 400) { throw "o servidor ainda responde, e assim a prova não prova nada." }
  $app = Open-Bridge
  Test-Agents "login-7-no-server-agents"
  Test-Profile "login-8-no-server-profile"
  $words = @(Get-Words)
  if ($words -ccontains "Entrar com GitHub") { throw "com o servidor em baixo, pede para entrar outra vez." }
  if (-not ($words -join " ").Contains("Sem contato com o servidor.")) { throw "o Perfil não diz que o servidor não responde: $($words -join ' | ')" }
  Write-Host "login-windows: com o servidor em baixo, a Bridge volta a abrir, mostra os agentes daqui e não esquece a conta."

  Wait-Until "a Bridge deixar de perguntar" { Test-Enabled "Tentar de novo" }
  $door = Open-Door
  $started += $door
  Wait-Until "a conta voltar sozinha ao Perfil, com o servidor de volta" { @(Get-Words) -ccontains "Computadores nesta conta" }
  Clear-OtherWindows $app.Id
  (Save-Window "login-9-server-back").Dispose()
  Write-Host "login-windows: o servidor volta, e o Perfil completa-se sem ninguém tocar."
}
catch {
  $why = $_
  try { (Save-Window "login-failed").Dispose() } catch { Write-Host "sem imagem da falha: $($_.Exception.Message)" }
  $logs = @("$work\door.log", "$work\server.log", "$work\app\claude.txt", "$work\app\bridge-stderr.txt", "$env:SystemDrive\Users\$person\AppData\Local\Bridge\Logs\bridge.log")
  foreach ($log in $logs) {
    if (Test-Path -LiteralPath $log) { Write-Host "--- $log"; Get-Content -LiteralPath $log -Encoding UTF8 -Tail 40 | Write-Host }
  }
  throw $why
}
finally {
  [System.IO.File]::WriteAllBytes($hosts, $hostsBefore)
  Get-Process -Name bridge, bridge-host, claude, msedge -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
  foreach ($one in $started) { if (-not $one.HasExited) { $one.Kill() } }
  if ($null -ne $trusted) { Remove-Item -LiteralPath "Cert:\LocalMachine\Root\$($trusted.Thumbprint)" -ErrorAction SilentlyContinue }
  Remove-LocalUser -Name $person -ErrorAction SilentlyContinue
}
