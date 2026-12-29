param([int]$Seconds = 10, [int]$LoadSeconds = 50, [switch]$Demo, [switch]$Tray)
$ErrorActionPreference = "Stop"
$root = Split-Path $PSScriptRoot -Parent
$exe = Join-Path $root "tauri\target\release\bridge.exe"
$shots = Join-Path $root "tauri\target\smoke"
$sha = if ($env:SMOKE_SHA) { $env:SMOKE_SHA } else { (& git -C $root rev-parse HEAD) }
if ($sha -cnotmatch '^[0-9a-f]{7,40}$') { throw "SMOKE_SHA devia ser um sha do git, e é '$sha'." }
$sha = $sha.Substring(0, 7)
if (-not (Test-Path -LiteralPath $exe)) {
  throw "não achei $exe. Monte antes: cd tauri; bun run tauri build --bundles nsis"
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

function Set-ShotFrame([System.Diagnostics.Process]$process, [string]$what) {
  $window = Get-BridgeWindow $process
  if ($null -eq $window) { throw "$what, a página já tinha aparecido, mas o processo não tem uma janela 'Bridge' pra ser posta dentro da tela antes do print." }
  $handle = [IntPtr]$window.Current.NativeWindowHandle
  $area = [System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea
  $margin = 16
  $width = [math]::Min(1120, $area.Width - 2 * $margin)
  $height = [math]::Min(760, $area.Height - 2 * $margin)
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

function Invoke-Named($page, [string]$name) {
  $found = @{ Button = $null }
  $app = $page.App
  $ready = { param($seen) ($seen -contains $name) -and ($null -ne ($found.Button = Find-Named $app $name)) }
  $pressing = Wait-Page $app $ready "antes de apertar '$name'" -Visible
  if (-not $pressing.Ready) { Fail-Page $pressing "a janela dizia '$name', mas a acessibilidade não achou esse botão à vista em $LoadSeconds s. O que ela diz: $($pressing.Texts -join ' | ')" }
  $press = $null
  if ($found.Button.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern, [ref]$press)) { $press.Invoke(); return }
  if ($found.Button.TryGetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern, [ref]$press)) { $press.Toggle(); return }
  throw "o botão '$name' não aceita ser apertado pela acessibilidade."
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

Write-Output "PASSO OK: esforço apertado: $effort"
