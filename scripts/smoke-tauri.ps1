param([int]$Seconds = 10, [int]$LoadSeconds = 50, [switch]$Demo, [switch]$Tray)
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
$exe = Join-Path $root "tauri\target\release\bridge.exe"
$shots = Join-Path $root "tauri\target\smoke"
$sha = if ($env:SMOKE_SHA) { $env:SMOKE_SHA } else { (& git -C $root rev-parse HEAD) }
if ($sha -cnotmatch '^[0-9a-f]{7,40}$') { throw "SMOKE_SHA devia ser um sha do git, e é '$sha'." }
$sha = $sha.Substring(0, 7)
if (-not (Test-Path -LiteralPath $exe)) {
  throw "não achei $exe. Monte antes: cd tauri; bun run tauri build --bundles nsis --config src-tauri/installer.conf.json (depois do scripts/stage-host.sh)"
}
if (Test-Path -LiteralPath $shots) { Remove-Item -LiteralPath $shots -Recurse -Force }
New-Item -ItemType Directory -Force -Path $shots | Out-Null
Add-Type -AssemblyName System.Windows.Forms, System.Drawing, UIAutomationClient, UIAutomationTypes, Microsoft.VisualBasic
$env:RUST_BACKTRACE = "1"
Add-Type -Namespace Smoke -Name Snap -MemberDefinition @'
[StructLayout(LayoutKind.Sequential)] public struct Pt { public int X; public int Y; }
[DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(Pt point);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassName(IntPtr window, System.Text.StringBuilder name, int size);
[DllImport("user32.dll")] public static extern IntPtr SendMessage(IntPtr window, uint message, IntPtr wParam, IntPtr lParam);
[DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint dx, uint dy, uint data, UIntPtr extra);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string name, IntPtr title);
[DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr window);
[DllImport("user32.dll")] public static extern bool IsIconic(IntPtr window);
[DllImport("user32.dll")] public static extern void SwitchToThisWindow(IntPtr window, bool altTab);
[DllImport("user32.dll")] public static extern bool PostMessage(IntPtr window, uint message, IntPtr wParam, IntPtr lParam);
'@
$script:borderSaid = $false
$settleMs = 600
. (Join-Path $PSScriptRoot "page-wait.ps1")
. (Join-Path $PSScriptRoot "windows-clear.ps1")

function Save-Screen([string]$path, $box = $null) {
  Start-Sleep -Milliseconds $settleMs
  $bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  if ($null -ne $box) { $bounds = New-Object System.Drawing.Rectangle ([int]$box.X), ([int]$box.Y), ([int]$box.Width), ([int]$box.Height) }
  $bitmap = New-Object System.Drawing.Bitmap $bounds.Width, $bounds.Height
  $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
  $graphics.CopyFromScreen($bounds.Location, [System.Drawing.Point]::Empty, $bounds.Size)
  $bitmap.Save($path, [System.Drawing.Imaging.ImageFormat]::Png)
  $graphics.Dispose()
  $bitmap.Dispose()
}

function Set-ShotFrame([System.Diagnostics.Process]$process, [string]$what, [int]$maxWidth = 1120, [int]$maxHeight = 760) {
  $window = Get-BridgeWindow $process
  if ($null -eq $window) { throw "$what, a página já tinha aparecido, mas o processo não tem uma janela 'Bridge' pra ser posta dentro da tela antes do print." }
  $handle = [IntPtr]$window.Current.NativeWindowHandle
  $area = [System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea
  $margin = 16
  $width = [math]::Min($maxWidth, $area.Width - 2 * $margin)
  $height = [math]::Min($maxHeight, $area.Height - 2 * $margin)
  $x = $area.Left + [math]::Floor(($area.Width - $width) / 2)
  $y = $area.Top + [math]::Floor(($area.Height - $height) / 2)
  Clear-OtherWindows $process.Id
  Start-Sleep -Milliseconds 500
  $state = $null
  $tries = 0
  while (-not $window.TryGetCurrentPattern([System.Windows.Automation.WindowPattern]::Pattern, [ref]$state) -and $tries -lt 20) {
    $tries++
    Start-Sleep -Milliseconds 250
  }
  if ($null -eq $state) {
    $about = $window.Current
    throw "$what, a janela da Bridge devia deixar a acessibilidade mudar o estado dela (o WindowPattern), e em 5 s não deixou. A janela que o processo dá: '$($about.Name)', classe $($about.ClassName), $($about.ControlType.ProgrammaticName), handle $handle."
  }
  if ($tries -gt 0) { Write-Host "$what, o WindowPattern da janela só veio depois de $tries tentativa(s) de 250 ms (handle $handle)." }
  if ($state.Current.WindowVisualState -ne [System.Windows.Automation.WindowVisualState]::Normal) {
    $state.SetWindowVisualState([System.Windows.Automation.WindowVisualState]::Normal)
  }
  $frame = $window.GetCurrentPattern([System.Windows.Automation.TransformPattern]::Pattern)
  $frame.Resize($width, $height)
  $frame.Move($x, $y)
  [System.Windows.Forms.Cursor]::Position = New-Object System.Drawing.Point ($area.Right - 2), ($area.Top + 2)
  Start-Sleep -Milliseconds 800
  $box = $window.Current.BoundingRectangle
  if ($box.Bottom -gt $area.Bottom -or $box.Right -gt $area.Right -or $box.Left -lt $area.Left -or $box.Top -lt $area.Top) {
    throw "$what, a janela devia caber na área de trabalho ($area), e ficou em $box."
  }
  $cursor = [System.Windows.Forms.Cursor]::Position
  if ($box.Contains($cursor.X, $cursor.Y)) { throw "$what, o ponteiro devia ficar fora da janela ($box), e está em $cursor." }
  [Microsoft.VisualBasic.Interaction]::AppActivate($process.Id)
  Start-Sleep -Milliseconds 500
  $top = Get-TopWindow ([System.Windows.Automation.AutomationElement]::FocusedElement)
  if ($null -eq $top -or $top.Current.NativeWindowHandle -ne $handle.ToInt32()) {
    $focusable = $window.FindFirst([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::IsKeyboardFocusableProperty, $true))
    if ($null -ne $focusable) { $focusable.SetFocus() }
    Start-Sleep -Milliseconds 500
    $top = Get-TopWindow ([System.Windows.Automation.AutomationElement]::FocusedElement)
  }
  if ($null -eq $top -or $top.Current.NativeWindowHandle -ne $handle.ToInt32()) {
    throw "$what, a janela da Bridge devia estar com o foco, pra o Mica e o Acrylic aparecerem, e o foco está em '$(if ($top) { $top.Current.Name } else { 'nada' })'."
  }
  $seen = Get-VisibleBox $window $box
  $behind = @()
  $aside = @()
  foreach ($other in @(Get-OtherWindows $process.Id)) {
    $said = "$($other.Said), em $($other.Box)"
    if ($other.Box.IntersectsWith($seen)) { $behind += $said } else { $aside += $said }
  }
  if ($behind.Count -gt 0) {
    $hint = if ($env:GITHUB_ACTIONS -ne "true") { " Fora do CI, o smoke não mexe nas suas janelas: feche ou mova essa e rode de novo." } else { "" }
    throw "$what, nenhuma janela devia ficar atrás da Bridge ($seen), porque o Acrylic desfoca o que está atrás, e estão: $($behind -join '; ').$hint"
  }
  if ($aside.Count -gt 0) { Write-Host "$what, fora da janela da Bridge e fora do print: $($aside -join '; ')." }
  return $seen
}

function Get-VisibleBox([System.Windows.Automation.AutomationElement]$window, $box) {
  $walker = [System.Windows.Automation.TreeWalker]::RawViewWalker
  $inner = $null
  $from = "pela barra de título"
  $child = $walker.GetFirstChild($window)
  while ($null -ne $child -and $null -eq $inner) {
    if ($child.Current.ControlType.Id -eq [System.Windows.Automation.ControlType]::TitleBar.Id) { $inner = $child.Current.BoundingRectangle }
    $child = $walker.GetNextSibling($child)
  }
  if ($null -eq $inner) {
    $from = "pela página da Bridge"
    $kind = [System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::ControlTypeProperty, [System.Windows.Automation.ControlType]::Document)
    $page = $window.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $kind)
    if ($null -ne $page) { $inner = $page.Current.BoundingRectangle }
  }
  $side = if ($null -ne $inner) { [math]::Round($inner.Left - $box.Left) } else { -1 }
  if ($side -le 0 -or $side -gt 16) {
    if (-not $script:borderSaid) { Write-Host "o print usa a caixa inteira da janela: a borda invisível não deu pra medir (pela barra de título nem pela página, deu $side)."; $script:borderSaid = $true }
    return $box
  }
  if (-not $script:borderSaid) { Write-Host "o print tira a borda invisível da janela: $side px à esquerda, à direita e embaixo, medida $from."; $script:borderSaid = $true }
  return New-Object System.Windows.Rect ($box.Left + $side), $box.Top, ($box.Width - 2 * $side), ($box.Height - $side)
}

function Get-BridgeWindow([System.Diagnostics.Process]$process) {
  $root = [System.Windows.Automation.AutomationElement]::RootElement
  $mine = [System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::ProcessIdProperty, $process.Id)
  $named = [System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::NameProperty, "Bridge")
  return $root.FindFirst([System.Windows.Automation.TreeScope]::Children, [System.Windows.Automation.AndCondition]::new($mine, $named))
}

function Get-TopWindow([System.Windows.Automation.AutomationElement]$element) {
  $root = [System.Windows.Automation.AutomationElement]::RootElement
  $walker = [System.Windows.Automation.TreeWalker]::ControlViewWalker
  $top = $element
  while ($null -ne $top) {
    $parent = $walker.GetParent($top)
    if ($null -eq $parent -or [System.Windows.Automation.Automation]::Compare($parent, $root)) { return $top }
    $top = $parent
  }
  return $null
}

function Get-TaskbarButton {
  $root = [System.Windows.Automation.AutomationElement]::RootElement
  $class = [System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::ClassNameProperty, "Shell_TrayWnd")
  $bar = $root.FindFirst([System.Windows.Automation.TreeScope]::Children, $class)
  if ($null -eq $bar) { return $null }
  $kind = [System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::ControlTypeProperty, [System.Windows.Automation.ControlType]::Button)
  return @($bar.FindAll([System.Windows.Automation.TreeScope]::Descendants, $kind) | Where-Object { $_.Current.Name -like "Bridge*" }) | Select-Object -First 1
}

function Push-Taskbar([System.Windows.Automation.AutomationElement]$button) {
  $spot = $button.Current.BoundingRectangle
  Write-Host "clique na barra de tarefas, em '$($button.Current.Name)' ($spot)."
  Set-Pointer ([int]($spot.X + $spot.Width / 2)) ([int]($spot.Y + $spot.Height / 2))
  Start-Sleep -Milliseconds 400
  Send-Mouse 0x0002
  Send-Mouse 0x0004
}

function Wait-Until([scriptblock]$ready, [string]$what) {
  $clock = [System.Diagnostics.Stopwatch]::StartNew()
  while (-not (& $ready)) {
    if ($clock.Elapsed.TotalSeconds -ge 15) { throw "em 15 s, $what." }
    Start-Sleep -Milliseconds 250
  }
}

function Get-FocusedName {
  try { return [System.Windows.Automation.AutomationElement]::FocusedElement.Current.Name } catch { return "" }
}

function Test-MinimizeAndBack {
  $app = Open-Bridge @("--demo", "--demo-dark", "--demo-first-open", "login")
  try {
    $page = Wait-Page $app { param($seen) $seen -contains "Entrar com GitHub" } "no login, antes de minimizar"
    if (-not $page.Ready) { Fail-Page $page "o login devia mostrar 'Entrar com GitHub'. O que ele diz: $($page.Texts -join ' | ')" }
    [void](Set-ShotFrame $app "no login, antes de minimizar")
    $app.Refresh()
    $handle = $app.MainWindowHandle
    $how = "pela barra de tarefas"
    $button = Get-TaskbarButton
    if ($null -ne $button) {
      Push-Taskbar $button
      Start-Sleep -Seconds 3
      if (-not [Smoke.Snap]::IsIconic($handle)) { Push-Taskbar $button }
    }
    else {
      $how = "pelo Alt+Tab, porque a barra de tarefas deste runner não mostra o botão da Bridge"
      [void][Smoke.Snap]::PostMessage($handle, 0x0112, [IntPtr]0xF020, [IntPtr]::Zero)
    }
    Wait-Until { [Smoke.Snap]::IsIconic($handle) } "a janela devia minimizar ($how)"
    Wait-Until { @(Get-LinesSince $page.Log $app.StartTime | Where-Object { $_.Contains("parou: a janela") }).Count -eq 1 } "a página devia dizer que parou, com a janela minimizada"
    if ($null -ne $button) { Push-Taskbar $button } else { [Smoke.Snap]::SwitchToThisWindow($handle, $true) }
    Wait-Until { -not [Smoke.Snap]::IsIconic($handle) } "a janela devia voltar ($how)"
    Wait-Until { @(Get-LinesSince $page.Log $app.StartTime | Where-Object { $_.Contains("voltou: a janela") }).Count -eq 1 } "a página devia dizer que voltou, com a janela à vista"
    Start-Sleep -Seconds 1
    $box = (Get-BridgeWindow $app).Current.BoundingRectangle
    $shot = Join-Path $shots "bridge-windows-first-back-$sha.png"
    $later = Join-Path ([System.IO.Path]::GetTempPath()) "bridge-first-back-$PID.png"
    Save-Screen $shot $box
    Start-Sleep -Seconds 1
    Save-Screen $later $box
    $same = (Get-FileHash -LiteralPath $shot).Hash -eq (Get-FileHash -LiteralPath $later).Hash
    Remove-Item -LiteralPath $later -Force
    if ($same) { throw "de volta à vista ($how), a animação do login devia andar, e dois prints com mais de 1 s entre eles são iguais: a página ficou sem foco ou em branco." }
    [System.Windows.Forms.SendKeys]::SendWait("{TAB}")
    $names = @("Entrar com GitHub", "Entrar com Google", "Como funciona")
    Wait-Until { $names -contains (Get-FocusedName) } "o Tab devia chegar a um botão do login sem clicar, depois de voltar ($how), e o foco está em '$(Get-FocusedName)'"
    Write-Host "minimizada e de volta $($how): a página parou, voltou, anda, e o Tab chegou a '$(Get-FocusedName)' sem clicar."
  }
  finally {
    if (-not $app.HasExited) { & taskkill /PID $app.Id /T /F | Out-Null }
  }
}

function Read-Window([IntPtr]$handle, [switch]$Visible) {
  $window = [System.Windows.Automation.AutomationElement]::FromHandle($handle)
  $frame = $window.Current.BoundingRectangle
  $all = $window.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
  if ($Visible) { $all = @($all | Where-Object { Test-OnScreen $_.Current.IsOffscreen $_.Current.BoundingRectangle $frame }) }
  return @($all | ForEach-Object { $_.Current.Name } | Where-Object { $_ })
}

function Get-FadedNames([System.Diagnostics.Process]$app, [string]$title, [string[]]$names) {
  $window = [System.Windows.Automation.AutomationElement]::FromHandle($app.MainWindowHandle)
  $boxes = @($window.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition) |
      ForEach-Object { [pscustomobject]@{ Name = $_.Current.Name; Box = $_.Current.BoundingRectangle } })
  $panel = $boxes | Where-Object { $_.Name -eq $title -and -not $_.Box.IsEmpty } | Sort-Object { $_.Box.Height } -Descending | Select-Object -First 1
  if ($null -eq $panel -or $panel.Box.Height -lt 200) { throw "a acessibilidade devia dar a área que rola da aba '$title', pra saber onde o esmaecido começa, e a maior caixa com esse nome é '$($panel.Box)'." }
  return @($names | Where-Object {
      $name = $_
      $mine = @($boxes | Where-Object { $_.Name -ceq $name })
      $mine.Count -eq 0 -or @($mine | Where-Object { -not (Test-ClearOfFade $_.Box $panel.Box 24) }).Count -gt 0
    })
}

function Get-PageProcesses([int]$appId) {
  $all = @(Get-CimInstance Win32_Process -Filter "Name = 'msedgewebview2.exe'")
  $ours = @{ $appId = $true }
  do {
    $grew = $false
    foreach ($process in $all) {
      if (-not $ours.ContainsKey([int]$process.ProcessId) -and $ours.ContainsKey([int]$process.ParentProcessId)) {
        $ours[[int]$process.ProcessId] = $true
        $grew = $true
      }
    }
  } while ($grew)
  return @($all | Where-Object { $ours.ContainsKey([int]$_.ProcessId) })
}

function Get-LogTime([string]$line) {
  $stamp = ($line -split ' ', 2)[0]
  $parsed = [datetime]::MinValue
  $ok = [datetime]::TryParse($stamp, [System.Globalization.CultureInfo]::InvariantCulture, [System.Globalization.DateTimeStyles]::RoundtripKind, [ref]$parsed)
  if ($ok) { return $parsed } else { return $null }
}

function Get-LoadTime([string]$appLog, [int]$appId) {
  if (-not (Test-Path -LiteralPath $appLog)) { return "sem o bridge.log, não dá pra dizer quanto a página levou" }
  $lines = @(Get-Content -LiteralPath $appLog -Encoding UTF8)
  $opened = @($lines | Where-Object { $_.Contains("abriu (pid $appId)") } | Select-Object -Last 1)
  if ($opened.Count -eq 0) { return "o bridge.log não tem o 'abriu (pid $appId)'" }
  $after = $lines[([array]::LastIndexOf($lines, $opened[0]))..($lines.Count - 1)]
  $loaded = @($after | Where-Object { $_.Contains("A p$([char]0xE1)gina carregou") } | Select-Object -First 1)
  if ($loaded.Count -eq 0) { return "a página não carregou depois do 'abriu (pid $appId)'" }
  $from = Get-LogTime $opened[0]
  $to = Get-LogTime $loaded[0]
  if ($null -eq $from -or $null -eq $to) { return "não li a hora das linhas do bridge.log" }
  return "a página carregou $([math]::Round(($to - $from).TotalSeconds, 2)) s depois do 'abriu' (pelo bridge.log)"
}

function Explain-Page($page) {
  $app = $page.App
  $client = "{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"
  $runtime = @(
    "HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\$client",
    "HKLM:\SOFTWARE\Microsoft\EdgeUpdate\Clients\$client",
    "HKCU:\SOFTWARE\Microsoft\EdgeUpdate\Clients\$client"
  ) | ForEach-Object { (Get-ItemProperty -LiteralPath $_ -Name pv -ErrorAction SilentlyContinue).pv } | Where-Object { $_ } | Select-Object -First 1
  if (-not $runtime) { $runtime = "não achei a versão" }
  $pages = Get-PageProcesses $app.Id
  $renderers = @($pages | Where-Object { $_.CommandLine -match '--type=renderer' }).Count
  $answer = if ($null -eq $page.FirstAnswer) { "a janela não disse nada em $($page.Waited) s de leitura" } elseif ($page.OnFirstRead) { "a janela já tinha texto na primeira leitura, $($page.FirstAnswer) s depois de abrir" } else { "a janela respondeu $($page.FirstAnswer) s depois de abrir" }
  $appLog = $page.Log
  $loads = if (Test-Path -LiteralPath $appLog) { @(Select-String -LiteralPath $appLog -SimpleMatch "A p$([char]0xE1)gina" | Select-Object -Last 4 | ForEach-Object { $_.Line }) } else { @() }
  $said = if ($loads.Count -gt 0) { $loads -join " / " } else { "nenhuma linha da página no log ($appLog): o WebView2 não começou a carregar" }
  $rise = @()
  if (Test-Path -LiteralPath $appLog) {
    $lines = @(Get-Content -LiteralPath $appLog -Encoding UTF8)
    $from = [array]::FindLastIndex($lines, [Predicate[string]] { param($line) $line.Contains("abriu (pid $($app.Id))") })
    if ($from -ge 0) { $rise = @($lines | Select-Object -Skip ($from + 1) -First 12) }
  }
  $between = if ($rise.Count -gt 0) { $rise -join " / " } else { "nada" }
  return "$(Get-LoadTime $appLog $app.Id); $answer; WebView2 $runtime; $($pages.Count) processo(s) do WebView2 da Bridge, $renderers da página; o log: $said; da subida até a página: $between"
}

function Get-FontLine([System.Diagnostics.Process]$app) {
  $appLog = if ($Demo) { Join-Path ([System.IO.Path]::GetTempPath()) "bridge-demo-$($app.Id)\Logs\bridge.log" } else { Join-Path $env:LOCALAPPDATA "Bridge\Logs\bridge.log" }
  if (-not (Test-Path -LiteralPath $appLog)) { return "sem o bridge.log, não dá pra dizer a fonte." }
  $said = @(Select-String -LiteralPath $appLog -SimpleMatch "A p$([char]0xE1)gina usa" | Select-Object -Last 1)
  if ($said.Count -eq 0) { return "a página não disse a fonte no log." }
  return $said[0].Line
}

function Get-AccentLine([System.Diagnostics.Process]$app) {
  $appLog = if ($Demo) { Join-Path ([System.IO.Path]::GetTempPath()) "bridge-demo-$($app.Id)\Logs\bridge.log" } else { Join-Path $env:LOCALAPPDATA "Bridge\Logs\bridge.log" }
  if (-not (Test-Path -LiteralPath $appLog)) { return "" }
  $said = @(Select-String -LiteralPath $appLog -SimpleMatch "Cor de destaque do Windows:" | Select-Object -Last 1)
  if ($said.Count -eq 0) { return "" }
  return $said[0].Line
}

function Get-RunLog([System.Diagnostics.Process]$process) {
  $demoLog = Join-Path ([System.IO.Path]::GetTempPath()) "bridge-demo-$($process.Id)\Logs\bridge.log"
  $file = if (Test-Path -LiteralPath $demoLog) { $demoLog } else { Join-Path $env:LOCALAPPDATA "Bridge\Logs\bridge.log" }
  if (-not (Test-Path -LiteralPath $file)) { return "nenhum bridge.log dessa execução ($demoLog)." }
  $tail = @(Get-Content -LiteralPath $file -Encoding UTF8 -Tail 25)
  return "as últimas linhas de $file`n$($tail -join "`n")"
}

function Get-ExitWords([int]$code) {
  $hex = '0x{0:X8}' -f $code
  if ($hex -eq '0xC0000409') { return "$hex, um panic do Rust com abort ou um __fastfail" }
  return "$code, $hex"
}

$stderrOf = @{}

function Open-Bridge([string[]]$arguments = @()) {
  $file = Join-Path ([System.IO.Path]::GetTempPath()) "bridge-stderr-$PID-$($stderrOf.Count).txt"
  $process = if ($arguments.Count -gt 0) {
    Start-Process -FilePath $exe -ArgumentList $arguments -PassThru -RedirectStandardError $file
  } else {
    Start-Process -FilePath $exe -PassThru -RedirectStandardError $file
  }
  $stderrOf[$process.Id] = $file
  return $process
}

function Get-Stderr([System.Diagnostics.Process]$process) {
  $file = $stderrOf[$process.Id]
  if (-not $file -or -not (Test-Path -LiteralPath $file)) { return "sem stderr guardado." }
  $said = @(Get-Content -LiteralPath $file -Encoding UTF8 -Tail 60)
  if ($said.Count -eq 0) { return "o stderr ficou vazio." }
  return "o stderr (RUST_BACKTRACE=1):`n$($said -join "`n")"
}

function Stop-Exited([System.Diagnostics.Process]$process, [string]$what) {
  throw "$what (saída $(Get-ExitWords $process.ExitCode)).`n$(Get-Stderr $process)`n$(Get-RunLog $process)"
}

function Find-Kind([System.Diagnostics.Process]$app, [string]$name, [System.Windows.Automation.ControlType]$kind) {
  $window = Get-BridgeWindow $app
  if ($null -eq $window) { return $null }
  $named = [System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::NameProperty, $name)
  $typed = [System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::ControlTypeProperty, $kind)
  return $window.FindFirst([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.AndCondition]::new($named, $typed))
}

function Show-Named($page, [string]$name, [System.Windows.Automation.ControlType]$kind) {
  $found = @{ Element = $null }
  $app = $page.App
  $ready = { param($seen) ($seen -contains $name) -and ($null -ne ($found.Element = Find-Kind $app $name $kind)) }
  $showing = Wait-Page $app $ready "antes de rolar até '$name'"
  if (-not $showing.Ready) { Fail-Page $showing "a página diz '$name', mas a acessibilidade não achou esse controle pra rolar até ele em $LoadSeconds s. O que ela diz: $($showing.Texts -join ' | ')" }
  $scroll = $null
  if ($found.Element.TryGetCurrentPattern([System.Windows.Automation.ScrollItemPattern]::Pattern, [ref]$scroll)) { $scroll.ScrollIntoView() } else { $found.Element.SetFocus() }
}

function Find-Named([System.Diagnostics.Process]$app, [string]$name) {
  $window = [System.Windows.Automation.AutomationElement]::FromHandle($app.MainWindowHandle)
  $named = New-Object System.Windows.Automation.PropertyCondition ([System.Windows.Automation.AutomationElement]::NameProperty), $name
  $button = $window.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $named)
  if ($null -eq $button) { return $null }
  if (-not (Test-OnScreen $button.Current.IsOffscreen $button.Current.BoundingRectangle $window.Current.BoundingRectangle)) { return $null }
  return $button
}

function Assert-NoSideScroll([System.Diagnostics.Process]$app, [string]$title, [string]$what) {
  $panel = Find-Kind $app $title ([System.Windows.Automation.ControlType]::Pane)
  if ($null -eq $panel) { throw "${what}: a acessibilidade devia ter o painel da aba '$title', e não tem." }
  $scroll = $null
  if (-not $panel.TryGetCurrentPattern([System.Windows.Automation.ScrollPattern]::Pattern, [ref]$scroll)) { throw "${what}: o painel da aba '$title' devia dizer se rola, e não diz." }
  $seen = $scroll.Current
  Write-Host "${what}: rola pro lado: $($seen.HorizontallyScrollable), à vista na largura: $([math]::Round($seen.HorizontalViewSize, 1))%."
  if ($seen.HorizontallyScrollable) { throw "${what}: o conteúdo passa da largura da janela, só $([math]::Round($seen.HorizontalViewSize, 1))% dele está à vista." }
}

function Get-WindowAt([int]$x, [int]$y) {
  $point = New-Object 'Smoke.Snap+Pt'
  $point.X = $x
  $point.Y = $y
  $handle = [Smoke.Snap]::WindowFromPoint($point)
  $class = New-Object System.Text.StringBuilder 128
  [void][Smoke.Snap]::GetClassName($handle, $class, 128)
  return @{ Handle = $handle; Class = $class.ToString() }
}

function Get-ScreenColor([int]$x, [int]$y) {
  $bitmap = New-Object System.Drawing.Bitmap 1, 1
  $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
  $graphics.CopyFromScreen($x, $y, 0, 0, (New-Object System.Drawing.Size 1, 1))
  $color = $bitmap.GetPixel(0, 0)
  $graphics.Dispose()
  $bitmap.Dispose()
  return $color
}

function Get-ButtonLight($spot) {
  $inside = Get-ScreenColor ([int]$spot.X + 6) ([int]$spot.Y + 6)
  $outside = Get-ScreenColor ([int]($spot.X - $spot.Width - 8)) ([int]$spot.Y + 6)
  return [Math]::Abs($inside.R - $outside.R) + [Math]::Abs($inside.G - $outside.G) + [Math]::Abs($inside.B - $outside.B)
}

function Test-SnapOverlay([System.Diagnostics.Process]$app, [string]$what, [string]$shot) {
  $grow = "Maximizar a janela"
  $shrink = "Restaurar a janela"
  $maxButton = Find-Named $app $grow
  if ($null -eq $maxButton) { throw "$what, a acessibilidade não achou o '$grow' à vista." }
  $spot = $maxButton.Current.BoundingRectangle
  $cx = [int]($spot.X + $spot.Width / 2)
  $cy = [int]($spot.Y + $spot.Height / 2)
  $over = Get-WindowAt $cx $cy
  if ($over.Class -ne "BridgeSnapOverlay") { throw "$what, no meio do '$grow' ($cx, $cy), a janela por cima devia ser a BridgeSnapOverlay (os snap layouts), e é '$($over.Class)'." }
  $where = [IntPtr](($cy -shl 16) -bor ($cx -band 0xFFFF))
  $hit = [Smoke.Snap]::SendMessage($over.Handle, 0x0084, [IntPtr]::Zero, $where).ToInt64()
  if ($hit -ne 9) { throw "$what, no meio do '$grow', o WM_NCHITTEST devia dar HTMAXBUTTON (9), e deu $hit." }
  $beside = Get-WindowAt ([int]($cx - $spot.Width)) $cy
  if ($beside.Class -eq "BridgeSnapOverlay") { throw "$what, no botão de minimizar, ao lado, a BridgeSnapOverlay não devia estar por cima." }
  Write-Host "$what, no '$grow' ($cx, $cy) fica a BridgeSnapOverlay, que responde HTMAXBUTTON; ao lado, '$($beside.Class)'."
  # O ponteiro sai de perto antes: pôr o ponteiro onde ele já está não move nada, e a janela dos snap
  # layouts só ouve a entrada quando ele se mexe.
  [System.Windows.Forms.Cursor]::Position = New-Object System.Drawing.Point ([int]($spot.X - 300)), ([int]($spot.Y + 300))
  Start-Sleep -Milliseconds 800
  $away = Get-ButtonLight $spot
  if ($away -gt 12) { throw "$what, com o ponteiro longe, o '$grow' devia estar apagado, e está aceso (diferença de cor $away)." }
  [System.Windows.Forms.Cursor]::Position = New-Object System.Drawing.Point $cx, $cy
  Start-Sleep -Milliseconds 1500
  $lit = Get-ButtonLight $spot
  if ($lit -le 12) { throw "$what, com o ponteiro parado em cima, o '$grow' devia acender, como no :hover, e segue apagado (diferença de cor $lit; longe, $away)." }
  Write-Host "$what, o '$grow' acende com o ponteiro em cima (diferença de cor $lit; longe, $away)."
  Save-Screen (Join-Path $shots $shot) (Get-BridgeWindow $app).Current.BoundingRectangle
  [Smoke.Snap]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero)
  [Smoke.Snap]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero)
  $page = Wait-Page $app { param($seen) $seen -contains $shrink } "$what, depois do clique de verdade no '$grow'" -Visible
  if (-not $page.Ready) { Fail-Page $page "$what, o clique de verdade no '$grow', pela janela dos snap layouts, devia maximizar a janela. O que ela diz: $($page.Texts -join ' | ')" }
  return $page
}

function Send-Mouse([uint32]$flags) {
  [Smoke.Snap]::mouse_event($flags, 0, 0, 0, [UIntPtr]::Zero)
}

function Set-Pointer([int]$x, [int]$y) {
  [System.Windows.Forms.Cursor]::Position = New-Object System.Drawing.Point $x, $y
}

function Move-Pressed([int]$fromX, [int]$fromY, [int]$byX, [int]$byY) {
  Set-Pointer $fromX $fromY
  Start-Sleep -Milliseconds 300
  Send-Mouse 0x0002
  Start-Sleep -Milliseconds 400
  for ($step = 1; $step -le 10; $step++) {
    Set-Pointer ([int]($fromX + $byX * $step / 10)) ([int]($fromY + $byY * $step / 10))
    Start-Sleep -Milliseconds 30
  }
  Start-Sleep -Milliseconds 200
  Send-Mouse 0x0004
  Start-Sleep -Milliseconds 500
}

function Test-WindowMenu {
  $menu = [Smoke.Snap]::FindWindow("#32768", [IntPtr]::Zero)
  return $menu -ne [IntPtr]::Zero -and [Smoke.Snap]::IsWindowVisible($menu)
}

function Wait-WindowMenu([bool]$open) {
  $clock = [System.Diagnostics.Stopwatch]::StartNew()
  while ($clock.Elapsed.TotalSeconds -lt 5) {
    if ((Test-WindowMenu) -eq $open) { return $true }
    Start-Sleep -Milliseconds 100
  }
  return $false
}

function Test-RowDrag([System.Diagnostics.Process]$app) {
  $grow = "Maximizar a janela"
  $shrink = "Restaurar a janela"
  $before = (Get-BridgeWindow $app).Current.BoundingRectangle
  $tab = (Find-Kind $app "Presets" ([System.Windows.Automation.ControlType]::TabItem)).Current.BoundingRectangle
  $first = (Find-Kind $app "Agentes" ([System.Windows.Automation.ControlType]::TabItem)).Current.BoundingRectangle
  $y = [int]($tab.Y + $tab.Height / 2)
  $x = [int](($before.X + $first.X) / 2)

  Move-Pressed $x $y 60 40
  $after = (Get-BridgeWindow $app).Current.BoundingRectangle
  if ([Math]::Abs($after.X - $before.X - 60) -gt 8 -or [Math]::Abs($after.Y - $before.Y - 40) -gt 8) { throw "arrastada 60 x 40 pela parte vazia da linha das abas, a janela devia ir junto, e foi de $before pra $after." }
  Move-Pressed ($x + 60) ($y + 40) -60 -40
  $back = (Get-BridgeWindow $app).Current.BoundingRectangle
  if ([Math]::Abs($back.X - $before.X) -gt 8 -or [Math]::Abs($back.Y - $before.Y) -gt 8) { throw "arrastada de volta, a janela devia estar em $before, e está em $back." }
  Write-Host "a parte vazia da linha das abas arrasta a janela: $before, $after e de volta $back."

  Move-Pressed ([int]($tab.X + $tab.Width / 2)) $y 60 40
  $still = (Get-BridgeWindow $app).Current.BoundingRectangle
  if ($still.X -ne $back.X -or $still.Y -ne $back.Y) { throw "apertar e puxar uma aba não devia mover a janela, e ela foi de $back pra $still." }

  Set-Pointer $x $y
  Start-Sleep -Milliseconds 700
  Send-Mouse 0x0008
  Send-Mouse 0x0010
  if (-not (Wait-WindowMenu $true)) { throw "o clique direito na parte vazia da linha das abas devia abrir o menu da janela." }
  Save-Screen (Join-Path $shots "bridge-windows-system-menu-$sha.png") (Get-BridgeWindow $app).Current.BoundingRectangle
  [System.Windows.Forms.SendKeys]::SendWait("{ESC}")
  if (-not (Wait-WindowMenu $false)) { throw "o Esc devia fechar o menu da janela." }
  Write-Host "o clique direito na linha das abas abre o menu da janela, e o Esc fecha."

  Start-Sleep -Milliseconds 700
  foreach ($click in 1..2) {
    Send-Mouse 0x0002
    Start-Sleep -Milliseconds 60
    Send-Mouse 0x0004
    Start-Sleep -Milliseconds 90
  }
  $page = Wait-Page $app { param($seen) $seen -contains $shrink } "depois do duplo clique na linha das abas" -Visible
  if (-not $page.Ready) { Fail-Page $page "o duplo clique na parte vazia da linha das abas devia maximizar a janela. O que ela diz: $($page.Texts -join ' | ')" }

  Start-Sleep -Milliseconds 700
  $big = (Get-BridgeWindow $app).Current.BoundingRectangle
  $bigX = [int]($big.X + 120)
  $bigTab = (Find-Kind $app "Presets" ([System.Windows.Automation.ControlType]::TabItem)).Current.BoundingRectangle
  $bigY = [int]($bigTab.Y + $bigTab.Height / 2)
  Move-Pressed $bigX $bigY 200 150
  $page = Wait-Page $app { param($seen) $seen -contains $grow } "depois de arrastar a janela maximizada" -Visible
  if (-not $page.Ready) { Fail-Page $page "arrastar a janela maximizada devia restaurar. O que ela diz: $($page.Texts -join ' | ')" }
  $loose = (Get-BridgeWindow $app).Current.BoundingRectangle
  if (-not $loose.Contains($bigX + 200, $bigY + 150)) { throw "arrastada da maximizada, a janela devia ficar sob o ponteiro ($($bigX + 200), $($bigY + 150)), e está em $loose." }
  Write-Host "o duplo clique maximiza, e arrastar a maximizada restaura e segue o ponteiro: $loose."
}

function Find-Pressable([System.Diagnostics.Process]$app, [string]$name) {
  $automation = [System.Windows.Automation.AutomationElement]
  $window = $automation::FromHandle($app.MainWindowHandle)
  $named = [System.Windows.Automation.PropertyCondition]::new($automation::NameProperty, $name)
  $invokes = [System.Windows.Automation.PropertyCondition]::new($automation::IsInvokePatternAvailableProperty, $true)
  $toggles = [System.Windows.Automation.PropertyCondition]::new($automation::IsTogglePatternAvailableProperty, $true)
  $presses = [System.Windows.Automation.OrCondition]::new($invokes, $toggles)
  $button = $window.FindFirst([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.AndCondition]::new($named, $presses))
  if ($null -eq $button) { return $null }
  if (-not (Test-OnScreen $button.Current.IsOffscreen $button.Current.BoundingRectangle $window.Current.BoundingRectangle)) { return $null }
  return $button
}

function Invoke-Named($page, [string]$name) {
  $found = @{ Button = $null }
  $app = $page.App
  $ready = { param($seen) ($seen -contains $name) -and ($null -ne ($found.Button = Find-Pressable $app $name)) }
  $pressing = Wait-Page $app $ready "antes de apertar '$name'" -Visible
  if (-not $pressing.Ready) { Fail-Page $pressing "a janela dizia '$name', mas a acessibilidade não achou esse botão à vista em $LoadSeconds s. O que ela diz: $($pressing.Texts -join ' | ')" }
  $press = $null
  if ($found.Button.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern, [ref]$press)) { $press.Invoke(); return }
  if ($found.Button.TryGetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern, [ref]$press)) { $press.Toggle(); return }
  throw "o botão '$name' não aceita ser apertado pela acessibilidade."
}

function Open-List($page, [string]$name) {
  $combo = [System.Windows.Automation.ControlType]::ComboBox
  $list = Find-Kind $page.App $name $combo
  if ($null -eq $list) { Fail-Page $page "a acessibilidade n$([char]0xE3)o achou a lista '$name'. O que ela diz: $($page.Texts -join ' | ')" }
  $box = $list.Current.BoundingRectangle
  Set-Pointer ([int]($box.X + $box.Width / 2)) ([int]($box.Y + $box.Height / 2))
  Start-Sleep -Milliseconds 300
  Send-Mouse 0x0002
  Start-Sleep -Milliseconds 100
  Send-Mouse 0x0004
  $clock = [System.Diagnostics.Stopwatch]::StartNew()
  $state = "sem estado"
  while ($clock.Elapsed.TotalSeconds -lt 5) {
    $pattern = $null
    $list = Find-Kind $page.App $name $combo
    if ($null -ne $list -and $list.TryGetCurrentPattern([System.Windows.Automation.ExpandCollapsePattern]::Pattern, [ref]$pattern)) { $state = "$($pattern.Current.ExpandCollapseState)" }
    if ($state -eq "Expanded") { return }
    Start-Sleep -Milliseconds 200
  }
  throw "cliquei na lista '$name' e ela n$([char]0xE3)o abriu em 5 s (estado: $state)."
}

function Test-PhotoChoice([System.Diagnostics.Process]$app) {
  $swap = "Trocar foto$([char]0x2026)"
  $remove = "Tirar a foto"
  $page = Wait-Page $app { param($seen) $seen -contains $swap } "antes de escolher uma foto" -Visible
  if (-not $page.Ready) { Fail-Page $page "o Perfil devia ter o bot$([char]0xE3)o '$swap'. O que ela diz: $($page.Texts -join ' | ')" }
  if ($page.Texts -contains $remove) { throw "sem foto, o Perfil n$([char]0xE3)o devia ter '$remove'." }
  $file = Join-Path ([System.IO.Path]::GetTempPath()) "bridge-photo-$PID.png"
  $drawn = [System.Drawing.Bitmap]::new(400, 200)
  $brush = [System.Drawing.Graphics]::FromImage($drawn)
  try {
    $brush.Clear([System.Drawing.Color]::OrangeRed)
    $drawn.Save($file, [System.Drawing.Imaging.ImageFormat]::Png)
  }
  finally {
    $brush.Dispose()
    $drawn.Dispose()
  }
  $button = Find-Named $app $swap
  if ($null -eq $button) { throw "o bot$([char]0xE3)o '$swap' devia estar $([char]0xE0) vista." }
  $box = $button.Current.BoundingRectangle
  Set-Pointer ([int]($box.X + $box.Width / 2)) ([int]($box.Y + $box.Height / 2))
  Start-Sleep -Milliseconds 300
  Send-Mouse 0x0002
  Start-Sleep -Milliseconds 100
  Send-Mouse 0x0004
  $clock = [System.Diagnostics.Stopwatch]::StartNew()
  $isOpen = $false
  while (-not $isOpen -and $clock.Elapsed.TotalSeconds -lt 20) {
    Start-Sleep -Milliseconds 200
    $asking = [Smoke.Snap]::FindWindow("#32770", [IntPtr]::Zero)
    $isOpen = $asking -ne [IntPtr]::Zero -and [Smoke.Snap]::IsWindowVisible($asking)
  }
  if (-not $isOpen) { throw "o '$swap' devia abrir a janela do Windows de escolher um arquivo, e em 20 s n$([char]0xE3)o abriu." }
  Start-Sleep -Milliseconds 1500
  [System.Windows.Forms.SendKeys]::SendWait(($file -replace '[+^%~(){}\[\]]', '{$0}') + "{ENTER}")
  $page = Wait-Page $app { param($seen) $seen -contains $remove } "depois de escolher a foto" -Visible
  Save-Screen (Join-Path $shots "bridge-windows-photo-chosen-$sha.png")
  Remove-Item -LiteralPath $file -ErrorAction SilentlyContinue
  if (-not $page.Ready) { Fail-Page $page "depois de escolher a foto, o Perfil devia ter '$remove'. O que ela diz: $($page.Texts -join ' | ')" }
  Write-Host "a foto escolhida na janela do Windows chegou ao Perfil."
}

function Get-WebViewCount {
  return @(Get-Process -Name "msedgewebview2" -ErrorAction SilentlyContinue).Count
}

function Test-ReopenAfterKill([string[]]$arguments, [string]$label, [double[]]$waits, [int]$times) {
  $seen = @()
  $rounds = @(for ($t = 0; $t -lt $times; $t++) { $waits })
  $rounds += 6
  for ($round = 0; $round -lt $rounds.Count; $round++) {
    $leftover = Get-WebViewCount
    $seen += $leftover
    $wait = $rounds[$round]
    $open = Open-Bridge $arguments
    try {
      $deadline = (Get-Date).AddSeconds($wait)
      while ((Get-Date) -lt $deadline -and -not $open.HasExited) { Start-Sleep -Milliseconds 100 }
      if ($open.HasExited) {
        Stop-Exited $open "aberta logo depois de um taskkill /F ($label, vez $($round + 1) de $($rounds.Count), morta $wait s depois de abrir, com $leftover processo(s) do WebView2 ainda de pé), a Bridge fechou sozinha"
      }
    }
    finally {
      if (-not $open.HasExited) { & taskkill /PID $open.Id /T /F | Out-Null }
      if (-not $open.WaitForExit(10000)) { throw "a Bridge (pid $($open.Id)) não fechou em 10 s depois do taskkill /F." }
    }
  }
  Write-Output "aberta $($rounds.Count) vezes logo depois de um taskkill /F ($label, morta $($waits -join '/') s depois de abrir), a Bridge não caiu. Processos do WebView2 de pé a cada abertura: $($seen -join ' ')."
}

function Get-CloseLines([string]$file, [datetime]$since) {
  try { return @(Get-LinesSince $file $since) }
  catch { return @() }
}

function Wait-Closed([System.Diagnostics.Process]$app, [IntPtr]$window, [string]$file, [datetime]$asked, [System.Diagnostics.Stopwatch]$clock, [string]$how) {
  $noteLimit = 5
  $exitLimit = 9
  $noted = $null
  $gone = $null
  $lines = @()
  while (-not $app.HasExited -and $clock.Elapsed.TotalSeconds -lt $noteLimit -and ($null -eq $noted -or $null -eq $gone)) {
    if ($null -eq $noted) {
      $lines = @(Get-CloseLines $file $asked)
      if (@($lines | Where-Object { $_.Contains("Fechando: sair.") }).Count -gt 0) { $noted = [math]::Round($clock.Elapsed.TotalSeconds, 2) }
    }
    if ($null -eq $gone -and -not [Smoke.Snap]::IsWindowVisible($window)) { $gone = [math]::Round($clock.Elapsed.TotalSeconds, 2) }
    Start-Sleep -Milliseconds 20
  }
  if (-not $app.HasExited -and ($null -eq $noted -or $null -eq $gone)) {
    $missing = @(if ($null -eq $noted) { "o 'Fechando: sair.' no log" }; if ($null -eq $gone) { "a janela fora da tela" })
    throw "$how, em $noteLimit s faltou $($missing -join ' e '). O bridge.log desde o pedido ($file):`n$($lines -join "`n")"
  }
  $rest = [int][math]::Max(0, $exitLimit * 1000 - $clock.Elapsed.TotalMilliseconds)
  if (-not $app.WaitForExit($rest)) {
    $alive = @(Get-PageProcesses $app.Id | ForEach-Object { "$($_.ProcessId) (filho de $($_.ParentProcessId))" })
    $pages = if ($alive.Count -gt 0) { $alive -join ', ' } else { "nenhum" }
    $said = @(Get-CloseLines $file $asked | Select-Object -Last 25)
    throw "$how, o app (pid $($app.Id)) não saiu em $exitLimit s. Processos do WebView2 dele ainda vivos: $pages. O bridge.log desde o pedido:`n$($said -join "`n")"
  }
  $notedSaid = if ($null -eq $noted) { "saiu antes de eu ler o log" } else { "'Fechando' no log em $noted s" }
  $goneSaid = if ($null -eq $gone) { "saiu antes de eu olhar a janela" } else { "janela fora da tela em $gone s" }
  Write-Host "o fechar, ${how}: o app saiu $([math]::Round($clock.Elapsed.TotalSeconds, 2)) s depois do pedido; $goneSaid; $notedSaid."
}

function Test-QuitAndReopen([int]$time) {
  $realLog = Join-Path $env:LOCALAPPDATA "Bridge\Logs\bridge.log"
  $sign = "Fechar a janela"
  $started = @()
  $old = Open-Bridge
  $started += $old
  try {
    $page = Wait-Page $old { param($seen) $seen -contains $sign } "antes do 'Sair' da bandeja" $false -Visible
    if (-not $page.Ready) { Fail-Page $page "a Bridge de verdade devia mostrar o botão '$sign' antes do 'Sair'. O que ela diz: $($page.Texts -join ' | ')" }
    $old.Refresh()
    $window = $old.MainWindowHandle
    $bar = [Smoke.Snap]::FindWindow("tray_icon_app", [IntPtr]::Zero)
    if ($bar -eq [IntPtr]::Zero) { throw "não achei a janela do ícone da bandeja da Bridge." }
    $area = [System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea
    Set-Pointer ([int]($area.Left + $area.Width / 2)) ([int]($area.Top + $area.Height / 2))
    if (-not [Smoke.Snap]::PostMessage($bar, 6002, [IntPtr]::Zero, [IntPtr]0x0205)) { throw "o ícone da bandeja não recebeu o clique direito." }
    if (-not (Wait-WindowMenu $true)) { throw "o clique direito no ícone da bandeja devia abrir o menu." }
    Start-Sleep -Milliseconds 300
    $asked = Get-Date
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    [System.Windows.Forms.SendKeys]::SendWait("{UP}{ENTER}")
    $new = @()
    $overlap = 0
    foreach ($click in 1..2) {
      $one = Open-Bridge
      $started += $one
      $new += $one
      if (-not $old.HasExited) { $overlap++ }
    }
    Wait-Closed $old $window $realLog $asked $clock "pelo 'Sair' da bandeja"
    while ($clock.Elapsed.TotalSeconds -lt 30 -and @($new | Where-Object { -not $_.HasExited }).Count -ne 1) { Start-Sleep -Milliseconds 100 }
    $kept = @($new | Where-Object { -not $_.HasExited })
    $left = @($new | Where-Object { $_.HasExited })
    if ($kept.Count -ne 1) { throw "aberta duas vezes logo depois do 'Sair', devia ficar uma Bridge, e ficaram $($kept.Count) (as que saíram: $(($left | ForEach-Object { $_.ExitCode }) -join ', ')). $(($new | ForEach-Object { Get-Stderr $_ }) -join "`n")" }
    if ($left[0].ExitCode -ne 0) { Stop-Exited $left[0] "das duas abertas logo depois do 'Sair', a que não ficou devia sair com 0" }
    $page = Wait-Page $kept[0] { param($seen) $seen -contains $sign } "aberta logo depois do 'Sair'" $false -Visible
    if (-not $page.Ready) { Fail-Page $page "aberta logo depois do 'Sair', a Bridge devia aparecer com o botão '$sign'. O que ela diz: $($page.Texts -join ' | ')" }
    $said = @(Get-LinesSince $realLog $asked)
    $opened = @($said | Where-Object { $_.Contains("abriu (pid") })
    $lost = @($said | Where-Object { $_.Contains("A abertura anterior") })
    if ($opened.Count -ne 1) { throw "depois do 'Sair', o log devia ter uma abertura, e tem $($opened.Count):`n$($said -join "`n")" }
    if ($lost.Count -gt 0) { throw "depois de um 'Sair' que terminou, a Bridge nova não devia reclamar da anterior:`n$($lost -join "`n")" }
    $took = @($said | Where-Object { $_.Contains("Fechou em ") })
    if ($took.Count -ne 1) { throw "o log devia dizer uma vez quanto o fechar levou:`n$($said -join "`n")" }
    Write-Output "'Sair' e abrir logo, vez ${time}: das 2 aberturas, $overlap com a antiga ainda de pé; ficou uma Bridge, à vista, e a outra saiu com 0. $($took[0])"
  }
  finally {
    foreach ($one in $started) {
      if (-not $one.HasExited) { & taskkill /PID $one.Id /T /F | Out-Null }
      if (-not $one.WaitForExit(10000)) { throw "a Bridge (pid $($one.Id)) não fechou em 10 s depois do taskkill /F." }
    }
  }
}

function Test-LateNotice {
  $sign = "Fechar a janela"
  $made = $false
  $place = [System.Threading.Mutex]::new($true, "Local\kiwibridge-uma-so-lugar", [ref]$made)
  if (-not $made) { throw "o lugar da Bridge já tinha dono antes do teste do aviso atrasado." }
  $notice = [System.Threading.EventWaitHandle]::new($false, [System.Threading.EventResetMode]::ManualReset, "Local\kiwibridge-uma-so-fechando")
  $call = [System.Threading.EventWaitHandle]::new($false, [System.Threading.EventResetMode]::AutoReset, "Local\kiwibridge-uma-so")
  $held = $true
  $started = @()
  try {
    $stuck = Open-Bridge
    $started += $stuck
    $page = Wait-Page $stuck { param($seen) @($seen | Where-Object { $_.Contains("não respondeu") }).Count -gt 0 } "com uma Bridge que não responde" $false
    if (-not $page.Ready) { Fail-Page $page "chamada uma Bridge que não responde nem fecha, a nova devia dizer isso. O que ela diz: $($page.Texts -join ' | ')" }
    Write-Output "com a antiga sem responder, a nova mostrou a mensagem em $($page.Waited) s."
    $stuck.Refresh()
    $stuck.CloseMainWindow() | Out-Null
    if (-not $stuck.WaitForExit(5000)) { throw "fechada a mensagem de que a antiga não respondeu, a Bridge nova devia sair." }

    while ($call.WaitOne(0)) { }
    $new = @(Open-Bridge) + @(Open-Bridge)
    $started += $new
    if (-not $call.WaitOne(20000)) { throw "com uma Bridge aberta, as novas deviam chamar a antiga." }
    Start-Sleep -Seconds 3
    $gone = @($new | Where-Object { $_.HasExited })
    if ($gone.Count -gt 0) { throw "sem resposta da antiga, nenhuma das duas novas devia sair, e saíram $($gone.Count)." }
    $notice.Set() | Out-Null
    Start-Sleep -Milliseconds 500
    $place.ReleaseMutex()
    $held = $false
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    while ($clock.Elapsed.TotalSeconds -lt 40 -and @($new | Where-Object { -not $_.HasExited }).Count -ne 1) { Start-Sleep -Milliseconds 100 }
    $kept = @($new | Where-Object { -not $_.HasExited })
    $left = @($new | Where-Object { $_.HasExited })
    if ($kept.Count -ne 1) { throw "abertas duas antes do aviso de fecho, devia ficar uma Bridge, e ficaram $($kept.Count)." }
    if ($left[0].ExitCode -ne 0) { Stop-Exited $left[0] "das duas abertas antes do aviso de fecho, a que não ficou devia sair com 0" }
    $page = Wait-Page $kept[0] { param($seen) $seen -contains $sign } "aberta antes do aviso de fecho" $false -Visible
    if (-not $page.Ready) { Fail-Page $page "aberta antes do aviso de fecho, a Bridge devia aparecer. O que ela diz: $($page.Texts -join ' | ')" }
    Write-Output "com o aviso de fecho 3 s atrasado e duas aberturas no meio, ficou uma Bridge, à vista, e a outra saiu com 0."
  }
  finally {
    foreach ($one in $started) {
      if (-not $one.HasExited) { & taskkill /PID $one.Id /T /F | Out-Null }
      $one.WaitForExit(10000) | Out-Null
    }
    if ($held) { $place.ReleaseMutex() }
    $place.Dispose()
    $notice.Dispose()
    $call.Dispose()
  }
}

function Test-WaitForTheOld {
  $sign = "Fechar a janela"
  $realLog = Join-Path $env:LOCALAPPDATA "Bridge\Logs\bridge.log"
  $made = $false
  $place = [System.Threading.Mutex]::new($true, "Local\kiwibridge-uma-so-lugar", [ref]$made)
  if (-not $made) { throw "o lugar da Bridge já tinha dono antes do teste da espera." }
  $notice = [System.Threading.EventWaitHandle]::new($true, [System.Threading.EventResetMode]::ManualReset, "Local\kiwibridge-uma-so-fechando")
  $held = $true
  $late = $null
  $new = $null
  try {
    $notice.Set() | Out-Null
    $late = Open-Bridge
    $page = Wait-Page $late { param($seen) @($seen | Where-Object { $_.Contains("terminou de sair") }).Count -gt 0 } "com uma Bridge que não acaba de fechar" $false
    if (-not $page.Ready) { Fail-Page $page "passado o prazo, a Bridge nova devia mostrar a mensagem de que a antiga ainda não terminou de sair. O que ela diz: $($page.Texts -join ' | ')" }
    Save-Screen (Join-Path $shots "bridge-windows-still-closing-$sha.png")
    Write-Output "com a antiga presa no fechar, a nova mostrou a mensagem em $($page.Waited) s."
    $late.Refresh()
    $late.CloseMainWindow() | Out-Null
    if (-not $late.WaitForExit(5000)) { throw "fechada a mensagem, a Bridge nova devia sair." }

    $asked = Get-Date
    $new = Open-Bridge
    Start-Sleep -Seconds 3
    if ($new.HasExited) { Stop-Exited $new "com a antiga fechando, a Bridge nova devia esperar, e saiu" }
    if (@(Get-LinesSince $realLog $asked).Count -gt 0) { throw "com a antiga fechando, a Bridge nova devia esperar antes de abrir, e já escreveu no log." }
    $place.ReleaseMutex()
    $held = $false
    $freed = Get-Date
    $page = Wait-Page $new { param($seen) $seen -contains $sign } "depois de a antiga sair" $false -Visible
    if (-not $page.Ready) { Fail-Page $page "com o lugar livre, a Bridge que esperava devia abrir. O que ela diz: $($page.Texts -join ' | ')" }
    Write-Output "com a antiga fechando, a nova esperou 3 s e abriu sozinha $([math]::Round(((Get-Date) - $freed).TotalSeconds, 1)) s depois de o lugar ficar livre."
  }
  finally {
    $stays = @()
    foreach ($one in @($late, $new)) {
      if ($null -eq $one) { continue }
      if (-not $one.HasExited) { & taskkill /PID $one.Id /T /F | Out-Null }
      if (-not $one.WaitForExit(10000)) { $stays += $one.Id }
    }
    if ($held) { $place.ReleaseMutex() }
    $place.Dispose()
    $notice.Dispose()
    if ($stays.Count -gt 0) { throw "a Bridge (pid $($stays -join ', ')) não fechou em 10 s depois do taskkill /F." }
  }
}

$app = if ($Demo) { Open-Bridge @("--demo") } else { Open-Bridge }
try {
  for ($i = 1; $i -le $Seconds; $i++) {
    Start-Sleep -Seconds 1
    if ($app.HasExited) { Stop-Exited $app "o app fechou sozinho em $i s" }
  }
  $app.Refresh()
  if ($app.MainWindowTitle -ne "Bridge") {
    throw "a janela devia se chamar 'Bridge' e se chama '$($app.MainWindowTitle)'."
  }
  $wanted = "Windows: voc$([char]0xEA) est$([char]0xE1) aqui"
  $session = "side-project-b1"
  $footer = "Mac $([char]0xB7) conectado"
  $demoWord = "Demonstra$([char]0xE7)$([char]0xE3)o"
  $page = Wait-Page $app { param($seen) $seen -contains $wanted -and (-not $Demo -or ($seen -contains $session -and $seen -contains $footer)) } "na primeira abertura" $Demo
  $texts = $page.Texts
  $story = Explain-Page $page
  Write-Output "a página: $story"
  Write-Output "a fonte: $(Get-FontLine $app)"
  $accent = Get-AccentLine $app
  $noAccent = "a p$([char]0xE1)gina n$([char]0xE3)o pediu a cor de destaque."
  Write-Output "a cor de destaque: $(if ($accent) { $accent } else { $noAccent })"
  Save-Screen (Join-Path $shots "bridge-windows-$sha.png")
  if ($texts -notcontains "Agentes") { Fail-Page $page "a janela não abriu na aba 'Agentes'. O que ela diz: $($texts -join ' | '). A página: $story" }
  if ($texts -notcontains $wanted) { Fail-Page $page "a janela não diz '$wanted'. O que ela diz: $($texts -join ' | ')" }
  if ($Demo -and $texts -notcontains $session) { throw "na demonstração, a aba Agentes devia mostrar o agente '$session'. O que ela diz: $($texts -join ' | ')" }
  if ($Demo -and $texts -notcontains $demoWord) { throw "na demonstração, o rodapé devia dizer '$demoWord'. O que a janela diz: $($texts -join ' | ')" }
  if ($accent -notmatch "#[0-9a-f]{6} no claro e #[0-9a-f]{6} no escuro") { throw "a Bridge devia ler a cor de destaque do Windows. O log diz: $(if ($accent) { $accent } else { $noAccent })" }
  if ($Demo -and $texts -notcontains $footer) { throw "na demonstração, o rodapé devia dizer '$footer' (o elo de exemplo está ligado). O que a janela diz: $($texts -join ' | ')" }
  $left = Join-Path ([System.IO.Path]::GetTempPath()) "bridge-demo-$($app.Id)"
  if ($Demo -and -not (Test-Path -LiteralPath $left)) { throw "na demonstração, a pasta $left devia existir com o app aberto." }
  $closeLog = Get-AppLog $app $Demo.IsPresent
  $closeWindow = $app.MainWindowHandle
  $closeAsked = Get-Date
  $closing = [System.Diagnostics.Stopwatch]::StartNew()
  if (-not $app.CloseMainWindow()) { throw "o app não recebeu o pedido de fechar." }
  Wait-Closed $app $closeWindow $closeLog $closeAsked $closing "pelo X da janela"
  if ($Demo -and (Test-Path -LiteralPath $left)) { throw "a demonstração fechou e deixou a pasta $left pra trás." }
  Write-Output "a Bridge em Tauri abriu, ficou de pé $Seconds s, disse '$wanted' e fechou (pid $($app.Id))."
}
finally {
  if (-not $app.HasExited) { & taskkill /PID $app.Id /T /F | Out-Null }
}

if ($Demo) {
  foreach ($theme in @("light", "dark")) {
    foreach ($section in @("agents", "bridge", "presets", "history", "settings")) {
      $tab = Open-Bridge @("--demo", "--section", $section, "--demo-$theme")
      try {
        Start-Sleep -Seconds 6
        if ($tab.HasExited) { Stop-Exited $tab "na demonstração, o app fechou sozinho na aba '$section' ($theme)" }
        $title = "Seus agentes est$([char]0xE3)o nos dois computadores"
        $page = Wait-Page $tab { param($seen) $seen -contains "Agentes" -and $seen -contains "Ajustes" -and ($section -ne "bridge" -or $seen -contains $title) } "na demonstração, na aba '$section' ($theme)"
        $box = if ($page.Ready) { Set-ShotFrame $tab "na aba '$section' ($theme)" } else { $null }
        Save-Screen (Join-Path $shots "bridge-windows-$section-$theme-$sha.png") $box
        if ($page.Texts -notcontains "Agentes" -or $page.Texts -notcontains "Ajustes") { Fail-Page $page "na demonstração, a aba '$section' ($theme) não mostrou as abas. O que ela diz: $($page.Texts -join ' | ')" }
        if (-not $page.Ready) { Fail-Page $page "na demonstração, a Ponte ($theme) devia ter o título '$title', que diz onde estão os agentes. O que ela diz: $($page.Texts -join ' | ')" }
      }
      finally {
        if (-not $tab.HasExited) { & taskkill /PID $tab.Id /T /F | Out-Null }
      }
    }
  }
  $build = (Get-ItemProperty "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion").CurrentBuildNumber
  Write-Output "o Windows do runner tem o build $($build), e o Mica pede 22000 ou mais."
  foreach ($glass in @("nenhum", "mica", "acrylic")) {
    foreach ($theme in @("light", "dark")) {
      foreach ($section in @("agents", "settings")) {
        $before = Get-WebViewCount
        $look = Open-Bridge @("--demo", "--section", $section, "--demo-$theme", "--demo-glass", $glass)
        try {
          $names = if ($section -eq "settings") { @("Neste Windows", "Abrir com o Windows", "Vidro da janela") } else { @("Windows: voc$([char]0xEA) est$([char]0xE1) aqui") }
          $name = $names -join "', '"
          $page = Wait-Page $look { param($said) @($names | Where-Object { $said -notcontains $_ }).Count -eq 0 } "com --demo-glass $glass, na aba '$section' ($theme)"
          $texts = $page.Texts
          $read = $page.Waited
          Start-Sleep -Seconds 2
          $box = if ($page.Ready) { Set-ShotFrame $look "com --demo-glass $glass, na aba '$section' ($theme)" } else { $null }
          Save-Screen (Join-Path $shots "bridge-windows-glass-$glass-$section-$theme-$sha.png") $box
          $lookLog = Join-Path ([System.IO.Path]::GetTempPath()) "bridge-demo-$($look.Id)\Logs\bridge.log"
          $loaded = Get-LoadTime $lookLog $look.Id
          $kicked = (Test-Path -LiteralPath $lookLog) -and (Select-String -LiteralPath $lookLog -SimpleMatch "a janela pediu o endere" -Quiet)
          $kick = if ($kicked) { " A página não tinha começado em 10 s, e a Bridge pediu o endereço do app de novo." } else { "" }
          Write-Output "vidro $glass, aba $section ($theme): $loaded; a espera acabou em $read s; $before processo(s) do WebView2 antes de abrir.$kick"
          if (-not $page.Ready) { Fail-Page $page "com --demo-glass $glass, a aba '$section' devia mostrar '$name' ($loaded). O que ela diz: $($texts -join ' | ')" }
          if ($section -eq "settings") {
            $order = @($texts | Where-Object { $names -contains $_ -or $_ -eq "Conex$([char]0xE3)o com o Mac" } | Select-Object -Unique)
            if (($order -join ' | ') -ne (($names + "Conex$([char]0xE3)o com o Mac") -join ' | ')) { throw "com --demo-glass $glass, o 'Abrir com o Windows' e o 'Vidro da janela' deviam estar no cart$([char]0xE3)o 'Neste Windows', antes da 'Conex$([char]0xE3)o com o Mac'. A ordem na tela: $($order -join ' | ')" }
          }
        }
        finally {
          if (-not $look.HasExited) { & taskkill /PID $look.Id /T /F | Out-Null }
        }
      }
    }
  }
  $sheet = Open-Bridge @("--demo", "--section", "agents", "--demo-new-session")
  try {
    $title = "Novo agente no Windows"
    $page = Wait-Page $sheet { param($seen) $seen -contains $title } "com --demo-new-session" -Visible
    $texts = $page.Texts
    Save-Screen (Join-Path $shots "bridge-windows-new-session-$sha.png")
    if ($texts -notcontains $title) { Fail-Page $page "com --demo-new-session, a aba Agentes devia abrir a folha '$title'. O que ela diz: $($texts -join ' | ')" }
    # T11310: com a folha aberta, os botões vão pro dialog (#11526), no mesmo canto, e a
    # janela dos snap layouts continua por cima do maximizar.
    [void](Test-SnapOverlay $sheet "com a folha '$title' aberta" "bridge-windows-snap-hover-sheet-$sha.png")
    Open-List $page "Pasta"
    Save-Screen (Join-Path $shots "bridge-windows-new-session-folders-$sha.png")
    Set-Pointer 0 0
  }
  finally {
    if (-not $sheet.HasExited) { & taskkill /PID $sheet.Id /T /F | Out-Null }
  }
  $alike = Open-Bridge @("--demo", "--section", "bridge", "--demo-names")
  try {
    $names = @(1, 2 | ForEach-Object { "loja-de-bicicletas-painel-novo-b$_" })
    $page = Wait-Page $alike { param($seen) @($names | Where-Object { $seen -notcontains $_ }).Count -eq 0 } "com --demo-names, na aba Ponte"
    Save-Screen (Join-Path $shots "bridge-windows-bridge-names-$sha.png")
    if (-not $page.Ready) { Fail-Page $page "com --demo-names, a Ponte devia dizer os nomes inteiros $($names -join ', '). O que ela diz: $($page.Texts -join ' | ')" }
  }
  finally {
    if (-not $alike.HasExited) { & taskkill /PID $alike.Id /T /F | Out-Null }
  }
  $readyApp = Open-Bridge @("--demo", "--section", "agents", "--demo-ready")
  try {
    $page = Wait-Page $readyApp { param($seen) $seen -contains "pronto" } "com --demo-ready"
    Save-Screen (Join-Path $shots "bridge-windows-ready-$sha.png")
    if (-not $page.Ready) { Fail-Page $page "com --demo-ready, um agente devia dizer 'pronto'. O que ela diz: $($page.Texts -join ' | ')" }
  }
  finally {
    if (-not $readyApp.HasExited) { & taskkill /PID $readyApp.Id /T /F | Out-Null }
  }
  foreach ($side in @("light", "dark")) {
    $waits = "precisa de voc$([char]0xEA) $([char]0xB7) n$([char]0xE3)o est$([char]0xE1) rodando"
    $leftApp = Open-Bridge @("--demo", "--section", "agents", "--demo-left", "--demo-$side")
    try {
      $page = Wait-Page $leftApp { param($seen) ($seen -contains $waits) -and ($seen -contains "Retomar o agente side-project-b2") } "com --demo-left"
      Save-Screen (Join-Path $shots "bridge-windows-left-$side-$sha.png")
      if (-not $page.Ready) { Fail-Page $page "com --demo-left, um agente devia dizer '$waits' e ter o bot$([char]0xE3)o Retomar. O que ela diz: $($page.Texts -join ' | ')" }
    }
    finally {
      if (-not $leftApp.HasExited) { & taskkill /PID $leftApp.Id /T /F | Out-Null }
    }
  }
  $folders = Open-Bridge @("--demo", "--section", "settings")
  try {
    $add = "Adicionar pasta$([char]0x2026)"
    $page = Wait-Page $folders { param($seen) ($seen -contains $add) -and ($seen -contains "side-project") } "com as Pastas dos projetos"
    if (-not $page.Ready) { Fail-Page $page "a Ajustes devia ter as Pastas dos projetos, com '$add'. O que ela diz: $($page.Texts -join ' | ')" }
    Show-Named $page $add ([System.Windows.Automation.ControlType]::Button)
    Start-Sleep -Milliseconds 800
    Save-Screen (Join-Path $shots "bridge-windows-project-folders-$sha.png")
    $stays = "A pasta e os arquivos continuam no computador."
    Invoke-Named $page "Esquecer"
    $page = Wait-Page $folders { param($seen) $seen -contains $stays } "depois de apertar 'Esquecer'"
    if (-not $page.Ready) { Fail-Page $page "depois de apertar 'Esquecer', a tela devia dizer '$stays'. O que ela diz: $($page.Texts -join ' | ')" }
    Start-Sleep -Milliseconds 500
    Save-Screen (Join-Path $shots "bridge-windows-project-folders-forget-$sha.png")
    Invoke-Named $page "Cancelar"
    $page = Wait-Page $folders { param($seen) ($seen -contains $add) -and ($seen -notcontains $stays) } "depois de cancelar o 'Esquecer'"
    if (-not $page.Ready) { Fail-Page $page "depois de cancelar, a tela devia voltar ao '$add'. O que ela diz: $($page.Texts -join ' | ')" }
    Invoke-Named $page $add
    $edit = [System.Windows.Automation.ControlType]::Edit
    $typed = "C:\code\docs"
    $path = "Caminho da pasta"
    $page = Wait-Page $folders { param($seen) $null -ne (Find-Kind $folders $path $edit) } "depois de apertar '$add'"
    if (-not $page.Ready) { Fail-Page $page "depois de apertar '$add', devia haver um campo '$path'. O que ela diz: $($page.Texts -join ' | ')" }
    (Find-Kind $folders $path $edit).GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).SetValue($typed)
    Start-Sleep -Milliseconds 300
    $panel = Find-Kind $folders "Ajustes" ([System.Windows.Automation.ControlType]::Pane)
    if ($null -eq $panel) { throw "a acessibilidade devia ter o painel da aba 'Ajustes', e n$([char]0xE3)o tem." }
    $roll = $panel.GetCurrentPattern([System.Windows.Automation.ScrollPattern]::Pattern)
    $same = [System.Windows.Automation.ScrollPattern]::NoScroll
    foreach ($place in @(100, 0, 100, 50, 0, 50)) {
      $before = (Find-Kind $folders $path $edit).Current.BoundingRectangle.Y
      $roll.SetScrollPercent($same, $place)
      $limit = [DateTime]::UtcNow.AddSeconds(5)
      do {
        Start-Sleep -Milliseconds 120
        $first = (Find-Kind $folders $path $edit).Current.BoundingRectangle.Y
      } while ([math]::Abs($first - $before) -le 2 -and [DateTime]::UtcNow -lt $limit)
      if ([math]::Abs($first - $before) -le 2) { throw "a Ajustes devia rolar a $place%, e em 5 s o campo '$path' n$([char]0xE3)o saiu de $before." }
      Start-Sleep -Milliseconds 600
      $later = (Find-Kind $folders $path $edit).Current.BoundingRectangle.Y
      Write-Host "Ajustes rolada a $place%: o campo '$path' estava em $first e ficou em $later."
      if ([math]::Abs($first - $later) -gt 2) { throw "a Ajustes saltou sozinha depois de rolar a $place%: o campo '$path' passou de $first para $later." }
    }
    $kept = (Find-Kind $folders $path $edit).GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).Current.Value
    if ($kept -ne $typed) { throw "o texto escrito no campo '$path' devia continuar l$([char]0xE1) depois de rolar, e ficou '$kept'." }
  }
  finally {
    if (-not $folders.HasExited) { & taskkill /PID $folders.Id /T /F | Out-Null }
  }
  foreach ($size in @("padrao", "maximo")) {
    $reading = Open-Bridge @("--demo", "--section", "presets", "--demo-text-size", $size)
    try {
      $button = [System.Windows.Automation.ControlType]::Button
      $bolt = "Agir sem pedir confirma$([char]0xE7)$([char]0xE3)o"
      $box = "Pode consultar arquivos fora da pasta"
      $below = "Instru$([char]0xE7)$([char]0xF5)es extras"
      $edit = [System.Windows.Automation.ControlType]::Edit
      $page = Wait-Page $reading { param($seen) ($seen -contains $bolt) -and ($seen -contains $box) } "antes de mexer na caixinha dos arquivos de fora"
      if (-not $page.Ready) { Fail-Page $page "a aba Presets devia ter '$box'. O que ela diz: $($page.Texts -join ' | ')" }
      if ((Find-Kind $reading $box $button).Current.IsEnabled) { throw "com o preset sem confirma$([char]0xE7)$([char]0xE3)o, '$box' devia estar travada." }
      $frame = Set-ShotFrame $reading "na aba Presets a 900 ($size)" 900
      Save-Screen (Join-Path $shots "bridge-windows-presets-narrow-$size-$sha.png") $frame
      Show-Named $page $below $edit
      Start-Sleep -Milliseconds 800
      Save-Screen (Join-Path $shots "bridge-windows-presets-reading-locked-$size-$sha.png") $frame
      foreach ($step in @(@{ Press = $bolt; Says = "no manual, o agente pede"; Name = "off" }, @{ Press = $box; Says = "chaves tamb$([char]0xE9)m"; Name = "on" })) {
        Show-Named $page $step.Press $button
        Invoke-Named $page $step.Press
        $page = Wait-Page $reading { param($seen) @($seen | Where-Object { $_.Contains($step.Says) }).Count -gt 0 } "depois de apertar '$($step.Press)'"
        if (-not $page.Ready) { Fail-Page $page "depois de apertar '$($step.Press)', a tela devia dizer '$($step.Says)'. O que ela diz: $($page.Texts -join ' | ')" }
        Show-Named $page $below $edit
        Start-Sleep -Milliseconds 800
        Save-Screen (Join-Path $shots "bridge-windows-presets-reading-$($step.Name)-$size-$sha.png") $frame
      }
    }
    finally {
      if (-not $reading.HasExited) { & taskkill /PID $reading.Id /T /F | Out-Null }
    }
  }
  $drafting = Open-Bridge @("--demo", "--section", "presets")
  try {
    $page = Wait-Page $drafting { param($seen) $seen -contains "Duplicar" } "antes de mexer no preset"
    $button = [System.Windows.Automation.ControlType]::Button
    $effort = @("baixo", "extra", "alto" | Where-Object { $null -ne (Find-Kind $drafting $_ $button) })[0]
    if ($null -eq $effort) { Fail-Page $page "a aba Presets devia ter os botões do Esforço. O que ela diz: $($page.Texts -join ' | ')" }
    Invoke-Named $page $effort
    $tab = Find-Kind $drafting "Agentes" ([System.Windows.Automation.ControlType]::TabItem)
    $tab.GetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern).Select()
    $title = "Descartar o que voc$([char]0xEA) mudou?"
    $page = Wait-Page $drafting { param($seen) $seen -contains $title } "depois de sair dos Presets com um rascunho" -Visible
    Save-Screen (Join-Path $shots "bridge-windows-presets-leave-$sha.png")
    if (-not $page.Ready) { Fail-Page $page "sair dos Presets com um rascunho devia perguntar '$title'. O que ela diz: $($page.Texts -join ' | ')" }
  }
  finally {
    if (-not $drafting.HasExited) { & taskkill /PID $drafting.Id /T /F | Out-Null }
  }
  foreach ($shot in @(
      @{ Word = "list"; Says = "docs-b2" },
      @{ Word = "moving"; Says = "Trazendo" },
      @{ Word = "orders"; Says = "O que muda nas ordens do Claude" },
      @{ Word = "silent"; Says = "Podem ter mudado"; Side = "-dark" },
      @{ Word = "silent"; Says = "Podem ter mudado"; Side = "-light" },
      @{ Word = "open"; Says = "Novo agente em Servidor" },
      @{ Word = "bring"; Says = "vai parar em Servidor" },
      @{ Word = "send"; Says = "Age sem pedir confirma$([char]0xE7)$([char]0xE3)o" },
      @{ Word = "hub"; Says = "Juntar computador" },
      @{ Word = "hubOther"; Says = "docs-b2" },
      @{ Word = "hubFull"; Says = "Loja" },
      @{ Word = "hubThree"; Says = "em 3 computadores" },
      @{ Word = "hubFive"; Says = "em 4 computadores" },
      @{ Word = "hubForget"; Says = "Vai vender ou dar" },
      @{ Word = "hubOne"; Says = "na sua conta" },
      @{ Word = "hubAway"; Says = "docs-b2" },
      @{ Word = "hubCut"; Says = "sem conta" },
      @{ Word = "hubForgot"; Says = "foi esquecido" },
      @{ Word = "hubStuck"; Says = "5 agentes precisam de você" },
      @{ Word = "hubStuckAll"; Says = "Ligar aqui mesmo assim" },
      @{ Word = "hubBig"; Says = "Continuar" },
      @{ Word = "hubBox"; Says = "Tentar de novo" },
      @{ Word = "hubNoClaude"; Says = "bridge-host find-claude" },
      @{ Word = "hubNobody"; Says = "Ligada. Nenhum agente aberto." },
      @{ Word = "hubOpens"; Says = "Abrir a Bridge quando este computador ligar?" },
      @{ Word = "hubHomeForget"; Says = "Mais detalhes" },
      @{ Word = "hubHomeOff"; Says = "Voltar a usar" },
      @{ Word = "hubStopped"; Says = "bridge-host start-over" },
      @{ Word = "hubNew"; Says = "Nenhum outro computador ainda"; Never = "Mac"; Side = "-dark" },
      @{ Word = "hubNew"; Says = "Nenhum outro computador ainda"; Never = "Mac"; Side = "-light" },
      @{ Word = "hubNew"; Says = "No other computers yet"; Never = "Mac"; Side = "-dark"; Tongue = "en" },
      @{ Word = "hubNew"; Says = "Junte outro computador para abrir agentes nele"; Never = "Mac"; Side = "-dark"; Section = "agents"; As = "-agents" },
      @{ Word = "hubNew"; Says = "Junte outro computador para abrir agentes nele"; Never = "Mac"; Side = "-light"; Section = "agents"; As = "-agents" },
      @{ Word = "hubNew"; Says = "Add another computer to start agents on it"; Never = "Mac"; Side = "-dark"; Section = "agents"; As = "-agents"; Tongue = "en" },
      @{ Word = "hubAwake"; Says = "enquanto 2 agentes de fora" },
      @{ Word = "hubUsed"; Says = "O que Servidor fez neste computador" },
      @{ Word = "hubUsed"; Says = "O que Servidor fez neste computador"; Side = "-dark" },
      @{ Word = "startAgain"; Says = "do zero" },
      @{ Word = "startAgainServer"; Says = "recebe agentes" },
      @{ Word = "joinNumbers"; Says = "no outro" },
      @{ Word = "joinConfirm"; Says = "duas vezes seguidas" },
      @{ Word = "joinNumbers"; Says = "no outro"; Still = "-reduzido" },
      @{ Word = "joinConfirm"; Says = "duas vezes seguidas"; Still = "-reduzido" },
      @{ Word = "joinTheirs"; Says = "Falta confirmar no outro computador" },
      @{ Word = "joinDone"; Says = "ligados" },
      @{ Word = "joinWrong"; Says = "pode estar no meio" },
      @{ Word = "joinUnsure"; Says = "se o outro terminou" },
      @{ Word = "joinVouch"; Says = "Falta o sim de um computador seu" },
      @{ Word = "vouch"; Says = "Autorizar mais um computador" },
      @{ Word = "vouchWrong"; Says = "pode estar no meio" },
      @{ Word = "profile"; Says = "Computadores nesta conta" },
      @{ Word = "profileMarked"; Says = "Quem pediu foi" },
      @{ Word = "profileAway"; Says = "continua funcionando" },
      @{ Word = "profileDelete"; Says = "Entrar de novo e marcar" },
      @{ Word = "profileSwitch"; Says = "Apagar a conta antiga" },
      @{ Word = "profilePhoto"; Says = "Tirar a foto" },
      @{ Word = "enter"; Says = "Entrar com GitHub" },
      @{ Word = "enterGithub"; Says = "Entrar com GitHub"; Never = "Google" },
      @{ Word = "enterOther"; Says = "outra conta" },
      @{ Word = "enterSwitched"; Says = "saiu da conta antiga" },
      @{ Word = "noticesOff"; Says = "desligadas no Windows"; Section = "settings" }
    )) {
    $still = "$($shot.Still)"
    $section = if ($shot.Section) { $shot.Section } else { "bridge" }
    $options = @("--demo", "--section", $section, "--demo-computer", $shot.Word)
    if ($still) { $options += @("--demo-motion", "reduzido") }
    $side = "$($shot.Side)"
    if ($side) { $options += "--demo$side" }
    $tongue = "$($shot.Tongue)"
    if ($tongue) { $options += @("--demo-language", $tongue); $tongue = "-$tongue" }
    $ponte = Open-Bridge $options
    try {
      $page = Wait-Page $ponte { param($seen) @($seen | Where-Object { $_.Contains($shot.Says) }).Count -gt 0 } "com --demo-computer $($shot.Word)"
      Start-Sleep -Milliseconds 800
      Save-Screen (Join-Path $shots "bridge-windows-computer-$($shot.Word)$($shot.As)$side$still$tongue-$sha.png")
      if ($shot.Never -and @($page.Texts | Where-Object { $_.Contains($shot.Never) }).Count -gt 0) { Fail-Page $page "com --demo-computer $($shot.Word), a tela n$([char]0xE3)o devia dizer '$($shot.Never)'. O que ela diz: $($page.Texts -join ' | ')" }
      if (-not $page.Ready) { Fail-Page $page "com --demo-computer $($shot.Word), a tela devia dizer '$($shot.Says)'. O que ela diz: $($page.Texts -join ' | ')" }
    }
    finally {
      if (-not $ponte.HasExited) { & taskkill /PID $ponte.Id /T /F | Out-Null }
    }
  }
  $chooser = Open-Bridge @("--demo", "--section", "bridge", "--demo-computer", "profile")
  try { Test-PhotoChoice $chooser }
  finally {
    if (-not $chooser.HasExited) { & taskkill /PID $chooser.Id /T /F | Out-Null }
  }
  $tight = Open-Bridge @("--demo", "--section", "bridge", "--demo-computer", "hubFull", "--demo-text-size", "maximo")
  try {
    $bring = "Trazer o web-server-exp pra c$([char]0xE1)"
    $page = Wait-Page $tight { param($seen) $seen -contains $bring -and @($seen | Where-Object { $_.Contains("batem") }).Count -gt 0 } "com seis computadores e um aviso, no texto Máximo"
    $box = Set-ShotFrame $tight "com seis computadores e um aviso, no texto Máximo" 916 600
    Save-Screen (Join-Path $shots "bridge-windows-computer-hubFull-maximo-900-$sha.png") $box
    if (-not $page.Ready) { Fail-Page $page "com seis computadores e um aviso, no texto Máximo, a Ponte devia dizer '$bring' e o aviso dos relógios. O que ela diz: $($page.Texts -join ' | ')" }
    $button = Find-Named $tight $bring
    if ($null -eq $button) { throw "com seis computadores e um aviso, no texto Máximo a 900 × 600, o botão '$bring' devia estar à vista sem rolar." }
    if ($null -ne $box) {
      $low = $button.Current.BoundingRectangle.Bottom
      if ($low -gt $box.Bottom - 75) { throw "com seis computadores e um aviso, no texto Máximo a 900 × 600, o botão '$bring' devia acabar acima do esmaecido do rodapé, e acaba em $low numa janela que acaba em $($box.Bottom)." }
    }
  }
  finally {
    if (-not $tight.HasExited) { & taskkill /PID $tight.Id /T /F | Out-Null }
  }
  $menu = Open-Bridge @("--demo", "--section", "agents", "--demo-menu")
  try {
    $item = "Copiar a pasta"
    $page = Wait-Page $menu { param($seen) $seen -contains $item } "com --demo-menu"
    $texts = $page.Texts
    Save-Screen (Join-Path $shots "bridge-windows-menu-$sha.png")
    if ($texts -notcontains $item) { Fail-Page $page "com --demo-menu, o primeiro agente devia abrir o menu com '$item'. O que ela diz: $($texts -join ' | ')" }
  }
  finally {
    if (-not $menu.HasExited) { & taskkill /PID $menu.Id /T /F | Out-Null }
  }
  # T11306: sem a barra do sistema, a janela maximiza pelo botão nosso, não passa da área de trabalho
  # (nem da tela nem da barra de tarefas) e volta pelo "Restaurar a janela".
  $big = Open-Bridge @("--demo", "--section", "agents")
  try {
    $grow = "Maximizar a janela"
    $shrink = "Restaurar a janela"
    $page = Wait-Page $big { param($seen) $seen -contains $grow } "antes de maximizar pela barra nossa" -Visible
    if (-not $page.Ready) { Fail-Page $page "sem a barra do sistema, a janela devia ter o botão '$grow' no canto (T11306). O que ela diz: $($page.Texts -join ' | ')" }
    Invoke-Named $page $grow
    $page = Wait-Page $big { param($seen) $seen -contains $shrink } "depois do '$grow'" -Visible
    if (-not $page.Ready) { Fail-Page $page "depois do '$grow', o botão devia virar '$shrink'. O que ela diz: $($page.Texts -join ' | ')" }
    Start-Sleep -Milliseconds 500
    Save-Screen (Join-Path $shots "bridge-windows-maximized-$sha.png")
    # Maximizada, a moldura de fora passa uns pixels da tela, como em toda janela do Windows (a borda
    # invisível de redimensionar). O que conta é o que se vê: a página, o "Bridge - Web content".
    $work = [System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea
    $frame = Get-BridgeWindow $big
    $outer = $frame.Current.BoundingRectangle
    $contentName = New-Object System.Windows.Automation.PropertyCondition ([System.Windows.Automation.AutomationElement]::NameProperty), "Bridge - Web content"
    $content = $frame.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $contentName)
    if ($null -eq $content) { throw "maximizada, a janela ($outer) não mostrou o 'Bridge - Web content' na acessibilidade, e não dá pra medir o que se vê." }
    $box = $content.Current.BoundingRectangle
    $past = $box.Left -lt $work.Left -or $box.Top -lt $work.Top -or $box.Right -gt $work.Right -or $box.Bottom -gt $work.Bottom
    if ($past) { throw "maximizada, a página ($box) passa da área de trabalho ($work): sai da tela ou fica sob a barra de tarefas (a moldura de fora: $outer)." }
    Write-Output "maximizada pela barra nossa, a página ocupa $box, dentro da área de trabalho $work (a moldura de fora, com a borda invisível: $outer)."
    Invoke-Named $page $shrink
    $page = Wait-Page $big { param($seen) $seen -contains $grow } "depois do '$shrink'" -Visible
    if (-not $page.Ready) { Fail-Page $page "depois do '$shrink', o botão devia voltar a '$grow'. O que ela diz: $($page.Texts -join ' | ')" }
    # T11310: por cima do botão de maximizar fica a janela nativa dos snap layouts do Windows 11, que
    # responde HTMAXBUTTON, mesmo depois de a página carregar e de maximizar e restaurar.
    $page = Test-SnapOverlay $big "na barra, restaurada" "bridge-windows-snap-hover-$sha.png"
    Invoke-Named $page $shrink
    $page = Wait-Page $big { param($seen) $seen -contains $grow } "depois do '$shrink', pela 2ª vez" -Visible
    if (-not $page.Ready) { Fail-Page $page "depois do '$shrink', o botão devia voltar a '$grow'. O que ela diz: $($page.Texts -join ' | ')" }
    Test-RowDrag $big
  }
  finally {
    if (-not $big.HasExited) { & taskkill /PID $big.Id /T /F | Out-Null }
  }
  foreach ($sample in @(@("nocturne-rose", "dark", "Nocturne Rose", "Tema escuro"), @("sunlit-parchment", "light", "Sunlit Parchment", "Tema claro"))) {
    $palette = $sample[0]
    $side = $sample[1]
    $themeName = $sample[2]
    $grid = $sample[3]
    $themed = Open-Bridge @("--demo", "--section", "settings", "--demo-$side", "--demo-palette", $palette, "--demo-scroll-to", "appearance-$side")
    try {
      $page = Wait-Page $themed { param($seen) $seen -contains $grid -and $seen -contains $themeName } "na Ajustes com --demo-palette $palette ($side), com --demo-scroll-to appearance-$side"
      if (-not $page.Ready) { Fail-Page $page "a Ajustes com --demo-palette $palette ($side) devia ter o cartão Aparência com '$grid' e '$themeName'. O que ela diz: $($page.Texts -join ' | ')" }
      $page = Wait-Page $themed { param($seen) $seen -contains $grid -and $seen -contains $themeName } "na Ajustes com --demo-palette $palette ($side), com a grade no alto da tela" -Visible
      $box = if ($page.Ready) { Set-ShotFrame $themed "na grade '$grid' ($palette)" } else { $null }
      Save-Screen (Join-Path $shots "bridge-windows-settings-$side-$palette-$sha.png") $box
      if (-not $page.Ready) { Fail-Page $page "com --demo-scroll-to appearance-$side, a grade '$grid' com '$themeName' devia estar à vista. O que se vê: $($page.Texts -join ' | ')" }
    }
    finally {
      if (-not $themed.HasExited) { & taskkill /PID $themed.Id /T /F | Out-Null }
    }
  }
  $book = Get-Content -Raw -Encoding UTF8 (Join-Path $root "Resources\themes.json") | ConvertFrom-Json
  foreach ($sample in @(@("dark", "Tema escuro"), @("light", "Tema claro"))) {
    $side = $sample[0]
    $grid = $sample[1]
    $names = @($book.themes | Where-Object { $_.appearance -eq $side } | ForEach-Object { $_.name })
    if ($names.Count -eq 0) { throw "o Resources/themes.json não tem nenhum tema do lado $side." }
    $first = $names[0]
    $last = $names[-1]
    $plain = Open-Bridge @("--demo", "--section", "settings", "--demo-$side", "--demo-scroll-to", "appearance-$side")
    try {
      $page = Wait-Page $plain { param($seen) $seen -contains $grid -and $seen -contains $first -and $seen -contains $last } "na Ajustes ($side), com --demo-scroll-to appearance-$side"
      if (-not $page.Ready) { Fail-Page $page "a Ajustes ($side) devia ter a grade '$grid' com os $($names.Count) temas do arquivo, de '$first' a '$last'. O que ela diz: $($page.Texts -join ' | ')" }
      $page = Wait-Page $plain { param($seen) $seen -contains $grid -and $seen -contains $first -and $seen -contains $last } "na Ajustes ($side), depois de rolar até a grade '$grid'" -Visible
      $box = if ($page.Ready) { Set-ShotFrame $plain "na grade '$grid' com os $($names.Count) temas" } else { $null }
      Save-Screen (Join-Path $shots "bridge-windows-appearance-$side-$sha.png") $box
      if (-not $page.Ready) { Fail-Page $page "com --demo-scroll-to appearance-$side, a grade '$grid' devia estar inteira à vista, de '$first' a '$last'. O que se vê: $($page.Texts -join ' | ')" }
      $faded = @(Get-FadedNames $plain "Ajustes" $names)
      if ($faded.Count -gt 0) { throw "no print da grade '$grid', os $($names.Count) temas deviam estar inteiros fora do esmaecido, e estes não estão: $($faded -join ', ')." }
      Write-Host "a grade '$grid' está inteira no print, com os $($names.Count) temas fora do esmaecido."
    }
    finally {
      if (-not $plain.HasExited) { & taskkill /PID $plain.Id /T /F | Out-Null }
    }
  }
  foreach ($side in @("dark", "light")) {
    $card = "Apagar os dados da Bridge neste computador"
    $stays = "Nada foi apagado."
    $erase = Open-Bridge @("--demo", "--section", "settings", "--demo-$side", "--demo-scroll-to", "erase")
    try {
      $page = Wait-Page $erase { param($seen) $seen -contains $card } "na Ajustes ($side), com --demo-scroll-to erase" -Visible
      if (-not $page.Ready) { Fail-Page $page "o fim da Ajustes devia ter o cartão '$card'. O que se vê: $($page.Texts -join ' | ')" }
      Save-Screen (Join-Path $shots "bridge-windows-erase-$side-$sha.png") (Set-ShotFrame $erase "no cartão '$card'")
      Invoke-Named $page "Apagar…"
      $page = Wait-Page $erase { param($seen) ($seen -contains "O que sai") -and ($seen -contains "O que fica") } "na pergunta antes de apagar ($side)" -Visible
      if (-not $page.Ready) { Fail-Page $page "a pergunta devia dizer o que sai e o que fica. O que se vê: $($page.Texts -join ' | ')" }
      Save-Screen (Join-Path $shots "bridge-windows-erase-ask-$side-$sha.png") (Set-ShotFrame $erase "na pergunta antes de apagar")
      Invoke-Named $page "Apagar"
      $page = Wait-Page $erase { param($seen) ("$seen").Contains($stays) } "na recusa ($side)" -Visible
      if (-not $page.Ready) { Fail-Page $page "na demonstração, apagar devia ser recusado. O que se vê: $($page.Texts -join ' | ')" }
      Save-Screen (Join-Path $shots "bridge-windows-erase-refused-$side-$sha.png") (Set-ShotFrame $erase "na recusa")
    }
    finally {
      if (-not $erase.HasExited) { & taskkill /PID $erase.Id /T /F | Out-Null }
    }
  }
  Test-MinimizeAndBack
  foreach ($sample in @(@("login", "login", 7, "light"), @("login", "login", 7, "dark"), @("waiting", "waiting", 7, "light"), @("waiting", "waiting", 7, "dark"), @("pairing", "film", 5.5, "dark"), @("agent", "film", 17, "light"), @("welcome", "film", 24, "dark"), @("welcome", "film", 24, "dark", "-maximo"), @("login", "login", 7, "dark", "", "-reduzido"), @("pairing", "film", 5.5, "dark", "", "-reduzido"), @("agent", "film", 17, "dark", "", "-reduzido"), @("welcome", "film", 24, "dark", "", "-reduzido"))) {
    $scene = $sample[0]
    $side = $sample[3]
    $want = @{ login = "Entrar com GitHub"; waiting = "Ainda tentando"; pairing = "Pular"; agent = "Pular"; welcome = "Pode começar" }[$scene]
    $large = "$($sample[4])"
    $options = @("--demo", "--demo-$side", "--demo-first-open", $sample[1], "--demo-first-open-at", $sample[2].ToString([System.Globalization.CultureInfo]::InvariantCulture))
    if ($large) { $options += @("--demo-text-size", "maximo") }
    $still = "$($sample[5])"
    if ($still) { $options += @("--demo-motion", "reduzido") }
    $width = if ($large) { 900 } else { 1120 }
    $height = if ($large) { 600 } else { 760 }
    $first = Open-Bridge $options
    try {
      $page = Wait-Page $first { param($seen) @($seen | Where-Object { $_ -like "*$want*" }).Count -gt 0 } "na primeira abertura ($scene, $side)"
      $box = if ($page.Ready) { Set-ShotFrame $first "na primeira abertura ($scene, $side$large)" $width $height } else { $null }
      Save-Screen (Join-Path $shots "bridge-windows-first-$scene-$side$large$still-$sha.png") $box
      if (-not $page.Ready) { Fail-Page $page "a primeira abertura ($scene, $side) devia mostrar '$want'. O que ela diz: $($page.Texts -join ' | ')" }
      $first.Refresh()
      foreach ($name in @("Minimizar a janela", "Maximizar a janela", "Fechar a janela")) {
        if ($null -eq (Find-Named $first $name)) { throw "na primeira abertura ($scene, $side$large), o botão '$name' devia estar à vista, dentro da janela." }
      }
    }
    finally {
      if (-not $first.HasExited) { & taskkill /PID $first.Id /T /F | Out-Null }
    }
  }
  foreach ($sample in @(@("channels-dark", "dark"), @("nocturne-rose", "dark"), @("channels-light", "light"), @("sunlit-parchment", "light"), @("cathode-amber", "dark"), @("ember-hollow", "dark"), @("silver-point-light", "light"))) {
    $palette = $sample[0]
    $side = $sample[1]
    $here = "Windows: voc$([char]0xEA) est$([char]0xE1) aqui"
    $close = @("cathode-amber", "ember-hollow", "silver-point-light") -contains $palette
    $options = @("--demo", "--section", "agents", "--demo-$side", "--demo-palette", $palette)
    if ($close) { $options += "--demo-failed" }
    $themed = Open-Bridge $options
    try {
      $page = Wait-Page $themed { param($seen) $seen -contains $here -and (-not $close -or @($seen | Where-Object { $_ -like "*falhou*" }).Count -gt 0) } "com --demo-palette $palette ($side)"
      $said = "Tema na primeira pintura: $palette."
      $lines = @()
      $clock = [System.Diagnostics.Stopwatch]::StartNew()
      while ($clock.Elapsed.TotalSeconds -lt 10) {
        $lines = @(Get-LinesSince $page.Log $themed.StartTime | Where-Object { $_.EndsWith($said) })
        if ($lines.Count -gt 0) { break }
        Start-Sleep -Milliseconds 500
      }
      $box = if ($page.Ready) { Set-ShotFrame $themed "com --demo-palette $palette ($side)" } else { $null }
      Save-Screen (Join-Path $shots "bridge-windows-agents-$side-$palette-$sha.png") $box
      if (-not $page.Ready) { Fail-Page $page "com --demo-palette $palette ($side), a aba Agentes devia mostrar '$here'$(if ($close) { " e um agente 'falhou'" }). O que ela diz: $($page.Texts -join ' | ')" }
      if ($lines.Count -eq 0) { Fail-Page $page "com --demo-palette $palette ($side), o bridge.log devia dizer '$said': o tema tem de estar na página antes do React." }
    }
    finally {
      if (-not $themed.HasExited) { & taskkill /PID $themed.Id /T /F | Out-Null }
    }
  }
  $titles = [ordered]@{ agents = "Agentes"; bridge = "Ponte"; presets = "Presets"; history = "Hist$([char]0xF3)rico"; settings = "Ajustes" }
  $hiddenEdge = 8
  foreach ($section in $titles.Keys) {
    $narrow = Open-Bridge @("--demo", "--section", $section, "--demo-light", "--demo-text-size", "maximo")
    try {
      $page = Wait-Page $narrow { param($seen) $seen -contains "Agentes" -and $seen -contains "Ajustes" } "no texto Máximo, na aba '$section', antes de estreitar a janela"
      if (-not $page.Ready) { Fail-Page $page "no texto Máximo, a aba '$section' não mostrou as abas. O que ela diz: $($page.Texts -join ' | ')" }
      foreach ($wide in @(976, 900)) {
        $box = Set-ShotFrame $narrow "no texto Máximo, na aba '$section' a $wide" ($wide + 2 * $hiddenEdge)
        if ($null -ne $box -and [math]::Abs($box.Width - $wide) -gt 2) { throw "no texto Máximo, na aba '$section', a janela à vista devia ter $wide de largura, e tem $($box.Width)." }
        if ($section -eq "bridge") { Save-Screen (Join-Path $shots "bridge-windows-text-maximo-narrow-$section-$wide-$sha.png") $box }
        Assert-NoSideScroll $narrow $titles[$section] "no texto Máximo, na aba '$section' a $wide"
      }
    }
    finally {
      if (-not $narrow.HasExited) { & taskkill /PID $narrow.Id /T /F | Out-Null }
    }
  }
  $said = "Texto na primeira pintura: maximo, movimento reduzido."
  foreach ($theme in @("light", "dark")) {
    foreach ($section in @("agents", "bridge", "presets", "settings")) {
      $large = Open-Bridge @("--demo", "--section", $section, "--demo-$theme", "--demo-text-size", "maximo", "--demo-motion", "reduzido")
      try {
        $page = Wait-Page $large { param($seen) $seen -contains "Agentes" -and $seen -contains "Ajustes" } "com --demo-text-size maximo, na aba '$section' ($theme)"
        $lines = @()
        $clock = [System.Diagnostics.Stopwatch]::StartNew()
        while ($clock.Elapsed.TotalSeconds -lt 10) {
          $lines = @(Get-LinesSince $page.Log $large.StartTime | Where-Object { $_.EndsWith($said) })
          if ($lines.Count -gt 0) { break }
          Start-Sleep -Milliseconds 500
        }
        $box = if ($page.Ready) { Set-ShotFrame $large "no texto Máximo, na aba '$section' ($theme)" } else { $null }
        Save-Screen (Join-Path $shots "bridge-windows-text-maximo-$section-$theme-$sha.png") $box
        if (-not $page.Ready) { Fail-Page $page "com --demo-text-size maximo, a aba '$section' ($theme) não mostrou as abas. O que ela diz: $($page.Texts -join ' | ')" }
        if ($lines.Count -eq 0) { Fail-Page $page "com --demo-text-size maximo e --demo-motion reduzido, o bridge.log devia dizer '$said': a escala e o movimento têm de estar na página antes do React." }
      }
      finally {
        if (-not $large.HasExited) { & taskkill /PID $large.Id /T /F | Out-Null }
      }
    }
  }
  foreach ($theme in @("light", "dark")) {
    foreach ($size in @("padrao", "maximo")) {
      $card = Open-Bridge @("--demo", "--section", "settings", "--demo-$theme", "--demo-text-size", $size)
      try {
        $page = Wait-Page $card { param($seen) $seen -contains "Tamanho do texto" -and $seen -contains "Movimento" } "na Ajustes ($theme, $size), antes de rolar até a Aparência"
        if (-not $page.Ready) { Fail-Page $page "a Ajustes ($theme, $size) devia ter o cartão Aparência com 'Tamanho do texto' e 'Movimento'. O que ela diz: $($page.Texts -join ' | ')" }
        Show-Named $page "Movimento" ([System.Windows.Automation.ControlType]::Group)
        $page = Wait-Page $card { param($seen) $seen -contains "Tamanho do texto" -and $seen -contains "Completo" -and $seen -contains "Reduzido" } "na Ajustes ($theme, $size), depois de rolar até a Aparência" -Visible
        $box = if ($page.Ready) { Set-ShotFrame $card "no cartão Aparência ($theme, $size)" } else { $null }
        Save-Screen (Join-Path $shots "bridge-windows-settings-appearance-$theme-$size-$sha.png") $box
        if (-not $page.Ready) { Fail-Page $page "depois de rolar, o 'Tamanho do texto' e o 'Movimento' (Completo e Reduzido) do cartão Aparência ($theme, $size) deviam estar à vista. O que se vê: $($page.Texts -join ' | ')" }
      }
      finally {
        if (-not $card.HasExited) { & taskkill /PID $card.Id /T /F | Out-Null }
      }
    }
  }
  $trayAsk = Open-Bridge @("--demo", "--demo-tray-ask")
  try {
    $choice = "Estacionar quem est$([char]0xE1) l$([char]0xE1) e liberar"
    $page = Wait-Page $trayAsk { param($seen) $seen -contains $choice } "com --demo-tray-ask" -Visible
    $texts = $page.Texts
    Save-Screen (Join-Path $shots "bridge-windows-tray-ask-$sha.png")
    if ($texts -notcontains $choice) { Fail-Page $page "com --demo-tray-ask, o pedido da bandeja devia abrir a Ponte com as duas escolhas ('$choice'). O que ela diz: $($texts -join ' | ')" }
  }
  finally {
    if (-not $trayAsk.HasExited) { & taskkill /PID $trayAsk.Id /T /F | Out-Null }
  }
  $card = Open-Bridge @("--demo", "--demo-approval", "--section", "bridge")
  try {
    Start-Sleep -Seconds 6
    if ($card.HasExited) { Stop-Exited $card "na demonstração, o app fechou sozinho com o cartão de aprovação" }
    $approve = "Aprovar com o Windows Hello"
    $page = Wait-Page $card { param($seen) $seen -contains $approve } "com --demo-approval" -Visible
    $said = $page.Texts
    Save-Screen (Join-Path $shots "bridge-windows-approval-$sha.png")
    if ($said -notcontains $approve -or $said -notcontains "Desligar tudo no Mac") {
      Fail-Page $page "com --demo-approval, a janela devia mostrar o cartão 'Desligar tudo no Mac' com '$approve'. O que ela diz: $($said -join ' | ')"
    }
  }
  finally {
    if (-not $card.HasExited) { & taskkill /PID $card.Id /T /F | Out-Null }
  }
  $long = Open-Bridge @("--demo", "--demo-approval-message", "--section", "bridge")
  try {
    Start-Sleep -Seconds 6
    if ($long.HasExited) { Stop-Exited $long "na demonstração, o app fechou sozinho com a mensagem inicial no cartão de aprovação" }
    $title = "Abrir um agente Builder na pasta padrão do Mac"
    $page = Wait-Page $long { param($seen) $seen -contains $title } "com --demo-approval-message" -Visible
    $said = $page.Texts
    Save-Screen (Join-Path $shots "bridge-windows-approval-message-$sha.png")
    if ($said -notcontains $title -or ($said -join "`n") -notmatch "Fim da mensagem") {
      Fail-Page $page "com --demo-approval-message, o cartão devia trazer '$title' e a mensagem inicial até o fim. O que ela diz: $($said -join ' | ')"
    }
  }
  finally {
    if (-not $long.HasExited) { & taskkill /PID $long.Id /T /F | Out-Null }
  }
  $agentCard = Open-Bridge @("--demo", "--demo-approval-agent", "--section", "agents")
  try {
    Start-Sleep -Seconds 6
    if ($agentCard.HasExited) { Stop-Exited $agentCard "na demonstração, o app fechou sozinho com a mensagem a um agente no cartão de aprovação" }
    $title = "Enviar uma mensagem pra web-server-exp no Mac"
    $page = Wait-Page $agentCard { param($seen) $seen -contains $title } "com --demo-approval-agent" -Visible
    $said = $page.Texts
    Save-Screen (Join-Path $shots "bridge-windows-approval-agent-$sha.png")
    if ($said -notcontains $title -or ($said -join "`n") -notmatch "age sem pedir confirma" -or ($said -join "`n") -notmatch "me diz se passou") {
      Fail-Page $page "com --demo-approval-agent, o cartão devia trazer '$title', o aviso de quem age sem pedir confirmação e a mensagem. O que ela diz: $($said -join ' | ')"
    }
  }
  finally {
    if (-not $agentCard.HasExited) { & taskkill /PID $agentCard.Id /T /F | Out-Null }
  }
  $shared = Open-Bridge @("--demo", "--demo-shared-folder", "--section", "bridge")
  try {
    $bring = "Trazer o web-server-exp pra c$([char]0xE1)"
    $page = Wait-Page $shared { param($seen) $seen -contains $bring -and @($seen | Where-Object { $_ -like "*trabalha na pasta*" }).Count -gt 0 } "com --demo-shared-folder" -Visible
    Save-Screen (Join-Path $shots "bridge-windows-shared-folder-$sha.png")
    if (-not $page.Ready) { Fail-Page $page "com --demo-shared-folder, a Ponte devia ter '$bring' e dizer que outro agente trabalha na mesma pasta. O que ela diz: $($page.Texts -join ' | ')" }
    Invoke-Named $page $bring
    $title = "H$([char]0xE1) outro agente na mesma pasta"
    $page = Wait-Page $shared { param($seen) $seen -contains $title -and $seen -contains "Trazer mesmo assim" } "depois do Trazer com a pasta partilhada" -Visible
    Save-Screen (Join-Path $shots "bridge-windows-shared-folder-ask-$sha.png")
    if (-not $page.Ready) { Fail-Page $page "trazer com a pasta partilhada devia perguntar '$title'. O que ela diz: $($page.Texts -join ' | ')" }
  }
  finally {
    if (-not $shared.HasExited) { & taskkill /PID $shared.Id /T /F | Out-Null }
  }
  $some = Open-Bridge @("--demo", "--demo-fail", "--section", "bridge")
  try {
    $bring = "Trazer 3 pra c$([char]0xE1)"
    $page = Wait-Page $some { param($seen) $seen -contains $bring } "com --demo-fail" -Visible
    if (-not $page.Ready) { Fail-Page $page "com --demo-fail, a Ponte devia ter '$bring'. O que ela diz: $($page.Texts -join ' | ')" }
    Invoke-Named $page $bring
    $approve = "Aprovar com o Windows Hello"
    $page = Wait-Page $some { param($seen) $seen -contains $approve } "depois do Trazer, com --demo-fail" -Visible
    if (-not $page.Ready) { Fail-Page $page "trazer 3 devia pedir '$approve'. O que ela diz: $($page.Texts -join ' | ')" }
    Invoke-Named $page $approve
    $page = Wait-Page $some { param($seen) @($seen | Where-Object { $_ -like "Chegou 1 de 3 no Windows.*docs-b2*saiu do Mac." }).Count -gt 0 } "depois de aprovar, com --demo-fail" -Visible
    Save-Screen (Join-Path $shots "bridge-windows-some-came-$sha.png")
    if (-not $page.Ready) { Fail-Page $page "com o segundo a falhar, a Ponte devia dizer 'Chegou 1 de 3 no Windows.', quem falhou e quem não saiu do Mac. O que ela diz: $($page.Texts -join ' | ')" }
  }
  finally {
    if (-not $some.HasExited) { & taskkill /PID $some.Id /T /F | Out-Null }
  }
  $stuck = Open-Bridge @("--demo", "--demo-stuck", "--section", "bridge")
  try {
    Start-Sleep -Seconds 6
    if ($stuck.HasExited) { Stop-Exited $stuck "na demonstração, o app fechou sozinho com a travessia presa" }
    $title = "A travessia do b2 ficou no meio"
    $note = "O `"Devolver ao Windows`" se faz na Bridge do Mac, por enquanto."
    $page = Wait-Page $stuck { param($seen) $seen -contains $title } "com --demo-stuck" -Visible
    $said = $page.Texts
    Save-Screen (Join-Path $shots "bridge-windows-stuck-$sha.png")
    if ($said -notcontains $title -or $said -notcontains $note) {
      Fail-Page $page "com --demo-stuck, a Ponte devia mostrar o cartão '$title' e a frase '$note'. O que ela diz: $($said -join ' | ')"
    }
  }
  finally {
    if (-not $stuck.HasExited) { & taskkill /PID $stuck.Id /T /F | Out-Null }
  }
  $first = Open-Bridge @("--demo", "--demo-ask", "--section", "agents")
  try {
    Start-Sleep -Seconds 6
    if ($first.HasExited) { Stop-Exited $first "na demonstração, o app fechou sozinho com a pergunta da primeira abertura" }
    $question = "A Bridge pode aceitar sozinha os avisos do Claude Code?"
    $page = Wait-Page $first { param($seen) $seen -contains $question } "com --demo-ask" -Visible
    $said = $page.Texts
    Save-Screen (Join-Path $shots "bridge-windows-ask-$sha.png")
    if ($said -notcontains $question) {
      Fail-Page $page "com --demo-ask, a janela devia mostrar a pergunta '$question'. O que ela diz: $($said -join ' | ')"
    }
  }
  finally {
    if (-not $first.HasExited) { & taskkill /PID $first.Id /T /F | Out-Null }
  }
  $sheet = Open-Bridge @("--demo", "--demo-start", "--section", "agents")
  try {
    Start-Sleep -Seconds 6
    if ($sheet.HasExited) { Stop-Exited $sheet "na demonstração, o app fechou sozinho com a folha Novo agente no Mac" }
    $title = "Novo agente no Mac"
    $page = Wait-Page $sheet { param($seen) $seen -contains $title } "com --demo-start" -Visible
    $said = $page.Texts
    Save-Screen (Join-Path $shots "bridge-windows-start-$sha.png")
    if ($said -notcontains $title) {
      Fail-Page $page "com --demo-start, a janela devia mostrar a folha '$title'. O que ela diz: $($said -join ' | ')"
    }
  }
  finally {
    if (-not $sheet.HasExited) { & taskkill /PID $sheet.Id /T /F | Out-Null }
  }
  $looked = Open-Bridge @("--demo", "--section", "agents")
  try {
    Start-Sleep -Seconds 6
    if ($looked.HasExited) { Stop-Exited $looked "na demonstração, o app fechou sozinho antes do Atualizar" }
    $page = Wait-Page $looked { param($seen) $seen -contains "Atualizar" } "antes do Atualizar"
    if (-not $page.Ready) { Fail-Page $page "a janela não tem o botão 'Atualizar'. O que ela diz: $($page.Texts -join ' | ')" }
    $looked.Refresh()
    $window = [System.Windows.Automation.AutomationElement]::FromHandle($looked.MainWindowHandle)
    $named = New-Object System.Windows.Automation.PropertyCondition ([System.Windows.Automation.AutomationElement]::NameProperty), "Atualizar"
    $button = $window.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $named)
    if ($null -eq $button) { Fail-Page $page "a janela diz 'Atualizar', mas a acessibilidade não achou o botão. O que ela diz: $($page.Texts -join ' | ')" }
    $button.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
    $back = $false
    for ($i = 0; $i -lt 20 -and -not $back; $i++) {
      Start-Sleep -Milliseconds 250
      $back = $button.Current.IsEnabled
    }
    $said = Read-Window $looked.MainWindowHandle
    Save-Screen (Join-Path $shots "bridge-windows-refresh-$sha.png")
    if (-not $back) { throw "depois do clique, o 'Atualizar' devia voltar a ficar ligado em 5 s." }
    $macSession = "web-server-exp"
    $invited = "Junte outro computador para abrir agentes nele e mud$([char]0xE1)-los de um para o outro."
    $unlinked = "Os agentes do Mac aparecem aqui quando as duas Bridges estiverem ligadas."
    if ($said -notcontains $session -or $said -notcontains $macSession -or $said -contains $unlinked -or $said -contains $invited) {
      throw "depois do Atualizar, a aba Agentes devia seguir com '$session' no Windows e '$macSession' no Mac. O que ela diz: $($said -join ' | ')"
    }
  }
  finally {
    if (-not $looked.HasExited) { & taskkill /PID $looked.Id /T /F | Out-Null }
  }
  foreach ($to in @(@($session, "windows"), @("web-server-exp", "mac"))) {
    $talk = Open-Bridge @("--demo", "--section", "agents")
    try {
      $write = "Enviar mensagem ao agente $($to[0])"
      $page = Wait-Page $talk { param($seen) $seen -contains $write } "antes do balão de mensagem" -Visible
      if (-not $page.Ready) { Fail-Page $page "a aba Agentes devia ter o botão '$write'. O que ela diz: $($page.Texts -join ' | ')" }
      Invoke-Named $page $write
      $title = "Mensagem pra $($to[0])"
      $page = Wait-Page $talk { param($seen) $seen -contains $title -and $seen -contains "Enviar" } "com o balão de mensagem" -Visible
      Save-Screen (Join-Path $shots "bridge-windows-message-$($to[1])-$sha.png")
      if (-not $page.Ready) { Fail-Page $page "o botão '$write' devia abrir o balão '$title' com o 'Enviar' à vista. O que ela diz: $($page.Texts -join ' | ')" }
    }
    finally {
      if (-not $talk.HasExited) { & taskkill /PID $talk.Id /T /F | Out-Null }
    }
  }
  $ending = Open-Bridge @("--demo", "--section", "agents")
  try {
    $isStop = { param($name) $name -like "Parar o agente *" -and $name -notlike "* no Mac" -and $name -notlike "*[?]" }
    $page = Wait-Page $ending { param($seen) @($seen | Where-Object { & $isStop $_ }).Count -gt 0 } "antes do Parar"
    if (-not $page.Ready) { Fail-Page $page "a aba Agentes devia ter o botão 'Parar o agente …' num agente do Windows. O que ela diz: $($page.Texts -join ' | ')" }
    $stop = @($page.Texts | Where-Object { & $isStop $_ })[0]
    Invoke-Named $page $stop
    $page = Wait-Page $ending { param($seen) @($seen | Where-Object { $_ -like "Parar o agente *[?]" }).Count -gt 0 } "depois do Parar" -Visible
    Save-Screen (Join-Path $shots "bridge-windows-end-$sha.png")
    if (-not $page.Ready) { Fail-Page $page "o 'Parar' devia abrir o cartão vermelho 'Parar o agente …?'. O que ela diz: $($page.Texts -join ' | ')" }
  }
  finally {
    if (-not $ending.HasExited) { & taskkill /PID $ending.Id /T /F | Out-Null }
  }
  $removing = Open-Bridge @("--demo", "--section", "presets")
  try {
    $page = Wait-Page $removing { param($seen) $seen -contains "Duplicar" } "antes do Duplicar"
    if (-not $page.Ready) { Fail-Page $page "a aba Presets devia ter o botão 'Duplicar'. O que ela diz: $($page.Texts -join ' | ')" }
    Invoke-Named $page "Duplicar"
    $page = Wait-Page $removing { param($seen) $seen -contains "Apagar" } "depois do Duplicar"
    if (-not $page.Ready) { Fail-Page $page "a cópia do preset devia ter o botão 'Apagar'. O que ela diz: $($page.Texts -join ' | ')" }
    Invoke-Named $page "Apagar"
    $page = Wait-Page $removing { param($seen) @($seen | Where-Object { $_ -like "Apagar o preset *[?]" }).Count -gt 0 } "depois do Apagar" -Visible
    Save-Screen (Join-Path $shots "bridge-windows-preset-remove-$sha.png")
    if (-not $page.Ready) { Fail-Page $page "o 'Apagar' devia abrir o cartão 'Apagar o preset …?'. O que ela diz: $($page.Texts -join ' | ')" }
  }
  finally {
    if (-not $removing.HasExited) { & taskkill /PID $removing.Id /T /F | Out-Null }
  }
  $closing = Open-Bridge @("--demo", "--section", "bridge")
  try {
    $page = Wait-Page $closing { param($seen) $seen -contains "Seus agentes est$([char]0xE3)o nos dois computadores" -and $seen -contains "Desligar tudo" } "antes do Desligar tudo"
    if (-not $page.Ready) { Fail-Page $page "a Ponte devia ter o título 'Seus agentes estão nos dois computadores' e o cartão 'Fim do dia' com o botão 'Desligar tudo'. O que ela diz: $($page.Texts -join ' | ')" }
    Invoke-Named $page "Desligar tudo"
    $page = Wait-Page $closing { param($seen) $seen -contains "Desligar todos os agentes?" } "depois do Desligar tudo" -Visible
    if (-not $page.Ready) { Fail-Page $page "o 'Desligar tudo' devia abrir a confirmação 'Desligar todos os agentes?'. O que ela diz: $($page.Texts -join ' | ')" }
    Start-Sleep -Seconds 2
    $page = Wait-Page $closing { param($seen) $seen -contains "Desligar todos os agentes?" } "2 s depois do Desligar tudo" -Visible
    Save-Screen (Join-Path $shots "bridge-windows-day-end-$sha.png")
    if (-not $page.Ready) { Fail-Page $page "a confirmação 'Desligar todos os agentes?' sumiu 2 s depois de abrir. O que ela diz: $($page.Texts -join ' | ')" }
  }
  finally {
    if (-not $closing.HasExited) { & taskkill /PID $closing.Id /T /F | Out-Null }
  }
  $freeing = Open-Bridge @("--demo", "--demo-free", "--section", "bridge")
  try {
    Start-Sleep -Seconds 6
    if ($freeing.HasExited) { Stop-Exited $freeing "na demonstração, o app fechou sozinho liberando o Windows" }
    $page = Wait-Page $freeing { param($seen) @($seen | Where-Object { $_ -like "ainda trabalhando:*" }).Count -gt 0 } "com --demo-free"
    Start-Sleep -Seconds 4
    $freeing.Refresh()
    $said = Read-Window $freeing.MainWindowHandle
    $waits = @($said | Where-Object { $_ -like "ainda trabalhando:*" })
    Save-Screen (Join-Path $shots "bridge-windows-free-wait-$sha.png")
    if ($waits.Count -ne 1 -or $waits[0] -notlike "*esperando há*") {
      Fail-Page $page "com --demo-free, a espera do Liberar devia ser uma linha só, com 'esperando há'. O que ela diz: $($said -join ' | ')"
    }
    $page = Wait-Page $freeing { param($seen) $seen -contains "Parar mesmo assim" } "no fim da espera do Liberar" -Visible
    Save-Screen (Join-Path $shots "bridge-windows-still-working-$sha.png")
    $asks = @($page.Texts | Where-Object { $_ -like "O Windows ainda*Nenhum agente do Windows foi parado." }).Count -gt 0
    if (-not $page.Ready -or -not $asks -or $page.Texts -notcontains "Esperar mais") {
      Fail-Page $page "com alguém ainda a trabalhar no fim da espera, a Bridge devia dizer que o Windows ainda não está livre e oferecer 'Esperar mais', 'Parar mesmo assim' e 'Deixar ligado'. O que ela diz: $($page.Texts -join ' | ')"
    }
    Invoke-Named $page "Deixar ligado"
    $page = Wait-Page $freeing { param($seen) $seen.Count -gt 0 -and $seen -notcontains "Parar mesmo assim" } "depois do Deixar ligado" -Visible
    if (-not $page.Ready) { Fail-Page $page "o 'Deixar ligado' devia fechar a pergunta. O que ela diz: $($page.Texts -join ' | ')" }
  }
  finally {
    if (-not $freeing.HasExited) { & taskkill /PID $freeing.Id /T /F | Out-Null }
  }
  $wrong = Open-Bridge @("--demo", "--section", "ponte")
  if (-not $wrong.WaitForExit(15000)) {
    & taskkill /PID $wrong.Id /T /F | Out-Null
    throw "um --section desconhecido devia fechar o app na hora, e ele ficou aberto."
  }
  if ($wrong.ExitCode -eq 0) { throw "um --section desconhecido devia sair com erro, e saiu com 0." }
  Test-ReopenAfterKill @("--demo") "demo" @(0, 0.5, 2) 2
  Write-Output "tirei um print de cada aba da demonstração, no claro e no escuro, da folha Novo agente, do menu do agente, da Ponte aberta pelo Liberar da bandeja, do cartão de aprovação, da pergunta da primeira abertura, da folha Novo agente no Mac, da aba Agentes depois do Atualizar, da espera do Liberar e do clique no aviso de build, do cartão do Parar e do Apagar um preset em $shots, e um --section desconhecido sai com erro."
}

if ($Demo) {
  $settings = Join-Path $env:APPDATA "KiwiBridge\settings.json"
  $madeSettings = -not (Test-Path -LiteralPath $settings)
  if ($madeSettings) {
    New-Item -ItemType Directory -Force -Path (Split-Path $settings -Parent) | Out-Null
    Set-Content -LiteralPath $settings -Value '{"aceitaAvisos":false}' -Encoding utf8NoBOM
  }
  $real = Open-Bridge
  try {
    Start-Sleep -Seconds $Seconds
    if ($real.HasExited) { Stop-Exited $real "fora da demonstração, o app fechou sozinho" }
    $page = Wait-Page $real { param($seen) $seen -contains $wanted } "fora da demonstração" $false
    $texts = $page.Texts
    Save-Screen (Join-Path $shots "bridge-windows-real-$sha.png")
    if ($texts -notcontains $wanted) { Fail-Page $page "fora da demonstração, a janela não diz '$wanted'. O que ela diz: $($texts -join ' | ')" }
    if ($texts -contains $demoWord) { throw "fora da demonstração, o rodapé não devia dizer '$demoWord'. O que a janela diz: $($texts -join ' | ')" }
    Write-Output "fora da demonstração, o rodapé não diz '$demoWord'."
  }
  finally {
    if (-not $real.HasExited) { & taskkill /PID $real.Id /T /F | Out-Null }
    if ($madeSettings) { Remove-Item -LiteralPath $settings -Force -ErrorAction SilentlyContinue }
  }
}

if ($Tray) {
  Add-Type -Namespace Smoke -Name Win32 -MemberDefinition '[DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hWnd);'
  $log = Join-Path $env:LOCALAPPDATA "Bridge\Logs\bridge.log"
  function Count-Log([string]$needle, [string]$file = $log) {
    if (-not (Test-Path -LiteralPath $file)) { return 0 }
    return @(Get-Content -LiteralPath $file -Encoding UTF8 | Where-Object { $_.Contains($needle) }).Count
  }
  function Wait-Log([string]$needle, [int]$before, [string]$what, [string]$file = $log) {
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    while ((Count-Log $needle $file) -le $before -and $clock.Elapsed.TotalSeconds -lt $LoadSeconds) { Start-Sleep -Milliseconds 500 }
    if ((Count-Log $needle $file) -le $before) {
      $tail = if (Test-Path -LiteralPath $file) { (Get-Content -LiteralPath $file -Encoding UTF8 -Tail 25) -join "`n" } else { "o arquivo nem existe." }
      throw "$what O log ($file) não ganhou a linha com '$needle'. O fim dele:`n$tail"
    }
  }
  $stopped = Count-Log "parou: a janela"
  $back = Count-Log "voltou: a janela"
  $open = Open-Bridge
  try {
    Start-Sleep -Seconds 8
    if ($open.HasExited) { Stop-Exited $open "a Bridge de verdade fechou sozinha" }
    $open.Refresh()
    if ($open.MainWindowTitle -ne "Bridge") { throw "a Bridge de verdade devia abrir com a janela 'Bridge' e mostra '$($open.MainWindowTitle)'." }
    $window = $open.MainWindowHandle
    if (-not [Smoke.Win32]::IsWindowVisible($window)) { throw "a janela da Bridge de verdade devia estar à vista antes de fechar." }
    if (-not $open.CloseMainWindow()) { throw "a Bridge de verdade não recebeu o pedido de fechar a janela." }
    Start-Sleep -Seconds 3
    $open.Refresh()
    if ($open.HasExited) { Stop-Exited $open "fechar a janela fechou a Bridge, e ela devia seguir na bandeja" }
    if ([Smoke.Win32]::IsWindowVisible($window)) { throw "fechar a janela devia esconder a janela, e ela segue à vista." }
    if ($open.MainWindowTitle -eq "Bridge") { throw "fechar a janela devia esconder a janela, e ainda há uma janela 'Bridge' à vista." }
    Wait-Log "parou: a janela" $stopped "com a janela na bandeja, a página devia saber que está escondida e parar."
    $again = Open-Bridge
    try {
      if (-not $again.WaitForExit(15000)) { throw "aberta de novo com a Bridge na bandeja, a segunda (pid $($again.Id)) devia sair logo e segue de pé." }
      if ($again.ExitCode -ne 0) { Stop-Exited $again "aberta de novo com a Bridge na bandeja, a segunda devia sair com 0" }
    }
    finally {
      if (-not $again.HasExited) { & taskkill /PID $again.Id /T /F | Out-Null }
    }
    for ($i = 0; $i -lt 10 -and -not [Smoke.Win32]::IsWindowVisible($window); $i++) { Start-Sleep -Milliseconds 500 }
    $bridges = @(Get-Process -Name "bridge" -ErrorAction SilentlyContinue)
    if ($bridges.Count -ne 1 -or $bridges[0].Id -ne $open.Id) { throw "aberta de novo, devia haver uma Bridge só (pid $($open.Id)), e há $($bridges.Count): $(($bridges | ForEach-Object { $_.Id }) -join ', ')." }
    if ($open.HasExited) { Stop-Exited $open "abrir de novo fechou a Bridge que estava na bandeja" }
    if (-not [Smoke.Win32]::IsWindowVisible($window)) { throw "abrir de novo devia trazer a janela da Bridge de volta, e ela segue escondida." }
    Wait-Log "voltou: a janela" $back "com a janela de volta, a página devia saber que está à vista."
    # T11306: o "Fechar a janela" da barra nossa pede o mesmo close do X do sistema, que passa pelo
    # CloseRequested e leva pra bandeja: a janela some e a Bridge segue de pé.
    $closeName = "Fechar a janela"
    $page = Wait-Page $open { param($seen) $seen -contains $closeName } "antes do '$closeName' da barra nossa" $false -Visible
    if (-not $page.Ready) { Fail-Page $page "a Bridge de verdade devia ter o botão '$closeName' no canto (T11306). O que ela diz: $($page.Texts -join ' | ')" }
    Invoke-Named $page $closeName
    for ($i = 0; $i -lt 10 -and [Smoke.Win32]::IsWindowVisible($window); $i++) { Start-Sleep -Milliseconds 500 }
    $open.Refresh()
    if ($open.HasExited) { Stop-Exited $open "o '$closeName' da barra nossa fechou a Bridge, e ela devia seguir na bandeja como com o X do sistema" }
    if ([Smoke.Win32]::IsWindowVisible($window)) { throw "o '$closeName' da barra nossa devia esconder a janela, como o X do sistema, e ela segue à vista." }
  }
  finally {
    if (-not $open.HasExited) { & taskkill /PID $open.Id /T /F | Out-Null }
    if (-not $open.WaitForExit(10000)) { throw "a Bridge de verdade (pid $($open.Id)) não fechou em 10 s." }
  }
  foreach ($time in 1..2) { Test-QuitAndReopen $time }
  Test-WaitForTheOld
  Test-LateNotice
  $stopped = Count-Log "parou: a janela"
  $hidden = Open-Bridge @("--na-bandeja")
  try {
    Start-Sleep -Seconds 8
    if ($hidden.HasExited) { Stop-Exited $hidden "aberta com --na-bandeja, a Bridge fechou sozinha" }
    $hidden.Refresh()
    if ($hidden.MainWindowTitle -eq "Bridge") { throw "aberta com --na-bandeja, a Bridge devia começar sem janela, e a janela 'Bridge' está à vista." }
    Wait-Log "parou: a janela" $stopped "aberta com --na-bandeja, a página devia começar parada."
  }
  finally {
    if (-not $hidden.HasExited) { & taskkill /PID $hidden.Id /T /F | Out-Null }
  }
  Test-ReopenAfterKill @() "real" @(0, 0.5, 2) 2
  $asked = Open-Bridge @("--demo", "--na-bandeja", "--demo-approval")
  $askedFolder = Join-Path ([System.IO.Path]::GetTempPath()) "bridge-demo-$($asked.Id)"
  $askedLog = Join-Path $askedFolder "Logs\bridge.log"
  try {
    Wait-Log "parou: a janela" 0 "aberta na bandeja, a demonstração devia começar com a página parada." $askedLog
    if ($asked.HasExited) { Stop-Exited $asked "a demonstração aberta na bandeja fechou sozinha" }
    $approve = "Aprovar com o Windows Hello"
    $page = Wait-Page $asked { param($seen) $seen -contains $approve } "com a demonstração na bandeja e o pedido do Windows Hello"
    $said = $page.Texts
    Save-Screen (Join-Path $shots "bridge-windows-tray-approval-$sha.png")
    if ($asked.MainWindowTitle -ne "Bridge") { throw "com um pedido do Windows Hello e a Bridge na bandeja, a janela devia vir à vista, e não veio." }
    if (-not [Smoke.Win32]::IsWindowVisible($asked.MainWindowHandle)) { throw "com um pedido do Windows Hello e a Bridge na bandeja, a janela devia estar à vista." }
    if ($said -notcontains $approve -or $said -notcontains "Desligar tudo no Mac") {
      Fail-Page $page "com a Bridge na bandeja, o pedido devia trazer a janela com o cartão 'Desligar tudo no Mac' e '$approve'. O que ela diz: $($said -join ' | ')"
    }
    Wait-Log "voltou: a janela" 0 "com o cartão na tela, a página devia saber que voltou." $askedLog
  }
  finally {
    if (-not $asked.HasExited) { & taskkill /PID $asked.Id /T /F | Out-Null }
    $asked.WaitForExit(10000) | Out-Null
    if (Test-Path -LiteralPath $askedFolder) { Remove-Item -LiteralPath $askedFolder -Recurse -Force -ErrorAction SilentlyContinue }
  }
  Write-Output "na bandeja: fechar a janela esconde e a Bridge segue de pé (pelo X do sistema e pelo "Fechar a janela" da barra nossa), abrir de novo traz a mesma janela de volta sem subir outra Bridge, a página para com a janela escondida e volta com ela, com --na-bandeja ela começa sem janela e parada, e um pedido do Windows Hello traz a janela da bandeja com o cartão."
}

