Add-Type -AssemblyName System.Windows.Forms, UIAutomationClient, UIAutomationTypes

function Get-OtherWindows([int]$keep) {
  $skip = @("Shell_TrayWnd", "Shell_SecondaryTrayWnd", "Progman", "WorkerW")
  $root = [System.Windows.Automation.AutomationElement]::RootElement
  $windows = $root.FindAll([System.Windows.Automation.TreeScope]::Children, [System.Windows.Automation.Condition]::TrueCondition)
  foreach ($other in $windows) {
    try {
      $about = $other.Current
      $box = $about.BoundingRectangle
      if ($about.ProcessId -eq $keep -or $skip -contains $about.ClassName -or $about.IsOffscreen -or $box.IsEmpty) { continue }
      $pattern = $null
      if ($other.TryGetCurrentPattern([System.Windows.Automation.WindowPattern]::Pattern, [ref]$pattern) -and $pattern.Current.WindowVisualState -eq [System.Windows.Automation.WindowVisualState]::Minimized) { continue }
      [pscustomobject]@{ Element = $other; ClassName = $about.ClassName; Box = $box; Said = "'$($about.Name)' ($($about.ClassName), pid $($about.ProcessId))" }
    }
    catch [System.Windows.Automation.ElementNotAvailableException] {
      # A janela fechou enquanto era lida, então ela já não está à vista.
    }
  }
}

function Clear-OtherWindows([int]$keep) {
  if ($env:GITHUB_ACTIONS -ne "true") {
    foreach ($other in @(Get-OtherWindows $keep)) {
      Write-Host "antes do print, a janela $($other.Said), em $($other.Box): ficou onde estava, porque fora do CI o smoke não mexe nas janelas da pessoa."
    }
    return
  }
  for ($pass = 1; $pass -le 3; $pass++) {
    $left = @(Get-OtherWindows $keep)
    if ($left.Count -eq 0) { return }
    Clear-WindowsOnce $left
    Start-Sleep -Milliseconds 500
  }
}

function Clear-WindowsOnce($windows) {
  $screen = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  foreach ($other in $windows) {
    $done = "ficou onde estava"
    try {
      $state = $null
      $move = $null
      $hasState = $other.Element.TryGetCurrentPattern([System.Windows.Automation.WindowPattern]::Pattern, [ref]$state)
      if ($hasState -and $other.ClassName -eq "#32770") {
        $state.Close()
        $done = "fechada, porque é um diálogo que a máquina do CI deixou aberto"
      }
      elseif ($hasState -and $state.Current.CanMinimize) {
        $state.SetWindowVisualState([System.Windows.Automation.WindowVisualState]::Minimized)
        $done = "minimizada"
      }
      elseif ($other.Element.TryGetCurrentPattern([System.Windows.Automation.TransformPattern]::Pattern, [ref]$move) -and $move.Current.CanMove) {
        $move.Move($screen.Right + 100, $screen.Bottom + 100)
        $done = "movida pra fora da tela"
      }
    }
    catch {
      # Uma janela que não deixa mexer fica onde está; a checagem do fim diz se ela ficou atrás da Bridge.
      $done = "ficou onde estava ($($_.Exception.Message))"
    }
    Write-Host "antes do print, a janela $($other.Said), em $($other.Box): $done."
  }
}
