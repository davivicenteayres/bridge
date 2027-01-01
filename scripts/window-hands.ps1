Add-Type -AssemblyName System.Windows.Forms, System.Drawing, UIAutomationClient, UIAutomationTypes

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
        if ("$($element.Current.Name)".Trim() -cne $name -or -not $element.Current.IsEnabled) { continue }
        if ($element.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern, [ref]$press)) { $press.Invoke(); $script:pressed = $true; break }
        if ($element.TryGetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern, [ref]$press)) { $press.Select(); $script:pressed = $true; break }
      }
      catch [System.Windows.Automation.ElementNotAvailableException] { continue }
    }
    $script:pressed
  }
}
