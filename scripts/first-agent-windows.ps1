param([Parameter(Mandatory)][string]$Claude, [Parameter(Mandatory)][string]$Shots, [int]$LoadSeconds = 60)
$ErrorActionPreference = "Stop"
if ($env:GITHUB_ACTIONS -ne "true") { throw "instala a Bridge e põe um claude imitado na pasta da pessoa: só corre no CI." }
. (Join-Path $PSScriptRoot "windows-clear.ps1")
. (Join-Path $PSScriptRoot "window-hands.ps1")
Add-Type -Namespace Bridge -Name Mouse -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
[DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
[DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint x, uint y, uint data, UIntPtr extra);
'@
$null = [Bridge.Mouse]::SetProcessDPIAware()
$root = Split-Path $PSScriptRoot -Parent
$place = Join-Path $env:LOCALAPPDATA "Bridge"
$data = Join-Path $env:APPDATA "KiwiBridge"
$program = Join-Path $env:USERPROFILE ".local\bin\claude.exe"
$work = Join-Path $env:RUNNER_TEMP "bridge-first-agent-$PID"
$log = Join-Path $place "Logs\bridge.log"
$app = $null
$setup = $null
$seen = @()
$download = Join-Path $work "download"
$policy = "HKLM:\SOFTWARE\Policies\Microsoft\Windows\System"
$guard = "HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer"

foreach ($used in $place, $data, $program) {
  if (Test-Path -LiteralPath $used) { throw "esta máquina não está limpa: já há $used" }
}
$installers = @(Get-ChildItem -LiteralPath (Join-Path $root "tauri\target\installer") -Filter "*-setup.exe" -File -Recurse)
if ($installers.Count -ne 1) { throw "devia haver um instalador, e há $($installers.Count)." }
if (-not (Test-Path -LiteralPath (Join-Path $installers[0].DirectoryName "open-on-windows.md"))) { throw "falta o texto de como abrir, ao lado do instalador." }
New-Item -ItemType Directory -Force -Path $Shots, $work, (Split-Path $program -Parent) | Out-Null
$Shots = (Resolve-Path -LiteralPath $Shots).Path

function Get-Setting([string]$key, [string]$name) {
  $said = Get-ItemProperty -LiteralPath $key -Name $name -ErrorAction SilentlyContinue
  if ($null -eq $said) { return "sem valor" }
  return "$($said.$name)"
}

function Set-ForPerson([string]$name, $value) {
  [Environment]::SetEnvironmentVariable($name, $value, "User")
  [Environment]::SetEnvironmentVariable($name, $value, "Process")
}

function Get-Warnings {
  foreach ($other in @(Get-OtherWindows 0)) {
    try {
      $parts = @($other.Element.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition))
      $words = @($other.Element.Current.Name) + @($parts | ForEach-Object { $_.Current.Name } | Where-Object { $_ })
    }
    catch [System.Windows.Automation.ElementNotAvailableException] { continue }
    $text = $words -join " | "
    if ($text -cmatch "Windows protected your PC") { [pscustomobject]@{ Kind = "smartscreen"; Parts = $parts; Text = $text } }
    elseif ($text -cmatch "Open File - Security Warning|publisher could not be verified") { [pscustomobject]@{ Kind = "attachment"; Parts = $parts; Text = $text } }
  }
}

function Push-Part($parts, [string]$name) {
  foreach ($part in $parts) {
    $press = $null
    try {
      if ("$($part.Current.Name)".Trim() -cne $name) { continue }
      if ($part.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern, [ref]$press)) { $press.Invoke(); return $true }
    }
    catch [System.Windows.Automation.ElementNotAvailableException] { continue }
  }
  return $false
}

function Open-Downloaded([string]$file) {
  Start-Process -FilePath (Join-Path $env:WINDIR "explorer.exe") -ArgumentList "`"$file`""
  $name = [System.IO.Path]::GetFileNameWithoutExtension($file)
  $clock = [System.Diagnostics.Stopwatch]::StartNew()
  while ($clock.Elapsed.TotalSeconds -lt $LoadSeconds) {
    $running = @(Get-Process -Name $name -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne [IntPtr]::Zero })
    if ($running.Count -gt 0) { return $running[0] }
    foreach ($warning in @(Get-Warnings)) {
      if ($script:seen -cnotcontains $warning.Kind) {
        $script:seen += $warning.Kind
        Start-Sleep -Milliseconds 700
        (Save-Window "first-agent-0-$($warning.Kind)").Dispose()
        Write-Host "aviso do Windows ($($warning.Kind)): $($warning.Text)"
      }
      if ($warning.Kind -ceq "smartscreen") {
        if (@($warning.Parts | Where-Object { $_.Current.Name -ceq "Run anyway" }).Count -gt 0) {
          (Save-Window "first-agent-0-smartscreen-more").Dispose()
          $null = Push-Part $warning.Parts "Run anyway"
        }
        else { $null = Push-Part $warning.Parts "More info" }
      }
      else { $null = Push-Part $warning.Parts "Run" }
    }
    Start-Sleep -Milliseconds 500
  }
  (Save-Window "first-agent-0-nothing").Dispose()
  $there = @(Get-OtherWindows 0 | ForEach-Object { $_.Said }) -join ", "
  throw "o instalador não abriu em $LoadSeconds s. Janelas à vista: $there"
}

function Push-WithMouse([string]$name) {
  $found = @(Get-Elements | Where-Object { $_.Current.ClassName -ceq "Button" -and $_.Current.IsEnabled -and -not $_.Current.IsOffscreen -and "$($_.Current.Name)".Trim() -ceq $name })
  if ($found.Count -ne 1) { throw "devia haver um botão '$name' à vista, e há $($found.Count)." }
  $box = $found[0].Current.BoundingRectangle
  $null = [Bridge.Mouse]::SetCursorPos([int]($box.X + $box.Width / 2), [int]($box.Y + $box.Height / 2))
  Start-Sleep -Milliseconds 200
  [Bridge.Mouse]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero)
  Start-Sleep -Milliseconds 60
  [Bridge.Mouse]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero)
  Write-Host "rato em '$name', $([int]$box.X),$([int]$box.Y)"
}

function Install-ByHand {
  $pages = 0
  while ($pages -lt 8) {
    $script:next = $null
    Wait-Until "a página $($pages + 1) do instalador" {
      $buttons = @(Get-Elements | Where-Object { $_.Current.ClassName -ceq "Button" -and $_.Current.IsEnabled } | ForEach-Object { "$($_.Current.Name)".Trim() })
      $script:next = @("Finish", "Install", "Next >") | Where-Object { $buttons -ccontains $_ } | Select-Object -First 1
      $null -ne $script:next
    }
    $next = $script:next
    $page = @(Get-Words | Where-Object { $_ }) -join " | "
    $pages++
    Write-Host "instalador, página ${pages}: $page"
    Clear-OtherWindows $app.Id
    (Save-Window "first-agent-0-setup-$pages").Dispose()
    if ($next -ceq "Finish") {
      $run = @(Get-Elements | Where-Object { "$($_.Current.Name)".Trim() -ceq "Run Bridge" })
      if ($run.Count -ne 1) { throw "a última página devia oferecer abrir a Bridge." }
      $ticked = $run[0].GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern).Current.ToggleState
      if ($ticked -ne [System.Windows.Automation.ToggleState]::On) { throw "abrir a Bridge no fim devia vir marcado, e está $ticked." }
      if ($pages -lt 3) { throw "o instalador só mostrou $pages páginas." }
      Push-WithMouse "Finish"
      return
    }
    Push-WithMouse $next
    Wait-Until "a página mudar" { (@(Get-Words | Where-Object { $_ }) -join " | ") -cne $page }
  }
  throw "o instalador passou de 8 páginas sem acabar."
}

function Get-Agents {
  $said = (& $program agents --json --all) -join "`n"
  if ($LASTEXITCODE -ne 0) { throw "o claude imitado saiu com $LASTEXITCODE." }
  return @($said | ConvertFrom-Json)
}

try {
  Copy-Item -LiteralPath $Claude -Destination $program
  Set-ForPerson "KB_FAKE_CLAUDE_HOME" $work
  Set-ForPerson "BRIDGE_LANGUAGE" "pt"
  New-Item -ItemType Directory -Force -Path $download | Out-Null
  $file = Join-Path $download $installers[0].Name
  Copy-Item -LiteralPath $installers[0].FullName -Destination $file
  Set-Content -LiteralPath $file -Stream "Zone.Identifier" -Value "[ZoneTransfer]", "ZoneId=3"
  Write-Host "SmartScreen nesta máquina: política '$(Get-Setting $policy "EnableSmartScreen")', Explorador '$(Get-Setting $guard "SmartScreenEnabled")'."
  Clear-OtherWindows 0
  $setup = Open-Downloaded $file
  $null = $setup.Handle
  $app = $setup
  if (@(Get-Agents).Count -ne 0) { throw "numa máquina limpa não devia haver agentes." }
  Install-ByHand
  $app = $null
  Wait-Until "a Bridge abrir, aberta pelo instalador" { @(Get-Process -Name bridge -ErrorAction SilentlyContinue).Count -gt 0 }
  $app = @(Get-Process -Name bridge)[0]
  $null = $app.Handle
  if ($app.Path -ine (Join-Path $place "bridge.exe")) { throw "abriu outra Bridge: $($app.Path)" }
  if (-not $setup.WaitForExit(20000)) { throw "o instalador não fechou depois de Finish." }
  if ($setup.ExitCode -ne 0) { throw "o instalador saiu com $($setup.ExitCode)." }
  Push-Button "Sim, pode aceitar sozinha"
  Wait-Until "a pergunta sair" { -not (@(Get-Words) -ccontains "Sim, pode aceitar sozinha") }
  Push-Button "Agente"
  Wait-Until "a folha do novo agente" { @(Get-Words) -ccontains "Novo agente no Windows" }
  Clear-OtherWindows $app.Id
  (Save-Window "first-agent-1-sheet").Dispose()
  Push-Button "Abrir"
  Wait-Until "o primeiro agente" { @(Get-Agents).Count -eq 1 }
  $name = @(Get-Agents)[0].name
  if (-not $name) { throw "o agente ficou sem nome." }
  Wait-Until "a folha fechar" { -not (@(Get-Words) -ccontains "Novo agente no Windows") }
  Wait-Until "o agente '$name' na lista" { @(Get-Words) -ccontains $name }
  Clear-OtherWindows $app.Id
  (Save-Window "first-agent-2-open").Dispose()
  $warned = if ($seen.Count -gt 0) { "O Windows avisou antes ($($seen -join ', ')), e deixou seguir." } else { "O Windows desta máquina não mostrou aviso nenhum: o do SmartScreen fica por ver." }
  Write-Host "first-agent-windows: numa máquina limpa, do instalador com a marca de baixado, nas janelas dele, ao primeiro agente, só com cliques. $warned"
}
catch {
  $why = $_
  try { (Save-Window "first-agent-failed").Dispose() } catch { Write-Host "sem imagem da falha: $($_.Exception.Message)" }
  if (Test-Path -LiteralPath $log) { Get-Content -LiteralPath $log -Encoding UTF8 -Tail 40 | Write-Host }
  throw $why
}
finally {
  if ($null -ne $setup -and -not $setup.HasExited) { Stop-Process -Id $setup.Id -Force -ErrorAction SilentlyContinue }
  foreach ($name in "KB_FAKE_CLAUDE_HOME", "BRIDGE_LANGUAGE") { [Environment]::SetEnvironmentVariable($name, [NullString]::Value, "User") }
  Get-Process -Name bridge, bridge-host, claude -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
  Start-Sleep -Seconds 1
  $uninstaller = Join-Path $place "uninstall.exe"
  if (Test-Path -LiteralPath $uninstaller) { Start-Process -FilePath $uninstaller -ArgumentList "/S", "_?=$place" -Wait }
  foreach ($folder in $work, $place, $data, $program) { Remove-Item -LiteralPath $folder -Recurse -Force -ErrorAction SilentlyContinue }
}
$left = @((Get-Item -LiteralPath "HKCU:\Environment").GetValueNames() | Where-Object { $_ -in "KB_FAKE_CLAUDE_HOME", "BRIDGE_LANGUAGE" })
if ($left.Count -gt 0) { throw "a prova deixou na conta da pessoa: $($left -join ', ')" }
