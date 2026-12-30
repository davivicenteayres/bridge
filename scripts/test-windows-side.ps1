$ErrorActionPreference = "Stop"
$failed = 0
$source = [System.IO.File]::ReadAllText((Join-Path $PSScriptRoot "../Sources/BridgeCore/SideFolder.swift")) -replace "`r`n", "`n"
$mark = 'static let script = #"""' + "`n"
$start = $source.IndexOf($mark) + $mark.Length
$script = (($source.Substring($start, $source.IndexOf('"""#', $start) - $start) -split "`n") -replace '^ {8}', '') -join "`n"
$encoded = [Convert]::ToBase64String([System.Text.Encoding]::Unicode.GetBytes("`$ProgressPreference='SilentlyContinue'`n" + $script))
$home1 = Join-Path ([System.IO.Path]::GetTempPath()) "bridge-side-$PID"
$root = Join-Path $home1 "from/one"
$realProfile = $env:USERPROFILE

function Test-Case([string]$What, [bool]$Ok, $Said) {
  if ($Ok) { return }
  Write-Output "  - $What. Disse: $($Said | ConvertTo-Json -Compress -Depth 4)"
  $script:failed++
}

function Invoke-Side($job) {
  $line = [Convert]::ToBase64String([System.Text.Encoding]::UTF8.GetBytes(($job | ConvertTo-Json -Compress -Depth 4)))
  $env:USERPROFILE = $home1
  try { $said = @($line | & powershell.exe -NoProfile -NonInteractive -OutputFormat Text -EncodedCommand $encoded 2>&1 | ForEach-Object { "$_" }) }
  finally { $env:USERPROFILE = $realProfile }
  return @{ Code = $LASTEXITCODE; Lines = $said }
}

function Get-Listed($said) {
  return @($said.Lines | Where-Object { $_ -like "file *" } | ForEach-Object {
      $words = $_ -split " "
      @{ sha = $words[1]; size = [long]$words[2]; path = [System.Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($words[3])) }
    })
}

try {
  New-Item -ItemType Directory -Force -Path (Join-Path $root "tool-results"), (Join-Path $root "subagents/model-calls"), (Join-Path $home1 "outside") | Out-Null
  $big = New-Object byte[] (3 * 1048576 + 17)
  (New-Object System.Random 7).NextBytes($big)
  $accent = "a$([char]0xE7)$([char]0xE3)o 1.txt"
  [System.IO.File]::WriteAllBytes((Join-Path $root "tool-results/b1.txt"), $big)
  [System.IO.File]::WriteAllText((Join-Path $root "subagents/model-calls/$accent"), "um")
  [System.IO.File]::WriteAllBytes((Join-Path $root "vazio.txt"), (New-Object byte[] 0))
  $secret = Join-Path $home1 "outside/secret.txt"
  [System.IO.File]::WriteAllText($secret, "fica")
  New-Item -ItemType Junction -Path (Join-Path $root "atalho") -Target (Join-Path $home1 "outside") | Out-Null

  $none = Invoke-Side @{ op = "tree"; path = "from/none" }
  Test-Case "uma pasta que não existe é uma lista vazia" ($none.Code -eq 0 -and $none.Lines.Count -eq 1 -and $none.Lines[0] -eq "root $((Join-Path $home1 "from\none").Length)") $none
  $tree = Invoke-Side @{ op = "tree"; path = "from/one" }
  $files = @(Get-Listed $tree)
  Test-Case "a lista traz os três arquivos" ($tree.Code -eq 0 -and $files.Count -eq 3 -and @($files.path) -contains "subagents/model-calls/$accent") $tree
  Test-Case "um atalho é dito e não seguido" (@($tree.Lines | Where-Object { $_ -like "skip *" }).Count -eq 1) $tree

  $packed = Invoke-Side @{ op = "pack"; path = "from/one"; archive = ".kiwibridge/a.side"; files = $files }
  Test-Case "empacota" ($packed.Code -eq 0 -and (Get-Item (Join-Path $home1 ".kiwibridge/a.side")).Length -eq ($files | ForEach-Object { $_.size } | Measure-Object -Sum).Sum) $packed
  New-Item -ItemType Directory -Force -Path (Join-Path $home1 "to/one") | Out-Null
  [System.IO.File]::WriteAllText((Join-Path $home1 "to/one/so-aqui.txt"), "aqui")
  $out = Invoke-Side @{ op = "unpack"; path = "to/one"; archive = ".kiwibridge/a.side"; files = $files }
  $arrived = @(Get-Listed (Invoke-Side @{ op = "tree"; path = "to/one" }))
  $same = @($files | Where-Object { $file = $_; @($arrived | Where-Object { $_.path -eq $file.path -and $_.sha -eq $file.sha }).Count -eq 1 })
  Test-Case "chega igual, e o que só estava lá fica" ($out.Code -eq 0 -and $same.Count -eq 3 -and $arrived.Count -eq 4) @($out, $arrived)

  $wrong = @($files | ForEach-Object { @{ path = $_.path; size = $_.size; sha = ("0" * 64) } })
  $bad = Invoke-Side @{ op = "unpack"; path = "to/two"; archive = ".kiwibridge/a.side"; files = $wrong }
  Test-Case "um pacote que não confere não grava nada" ($bad.Code -eq 6 -and -not (Test-Path (Join-Path $home1 "to/two")) -and -not (Test-Path (Join-Path $home1 ".kiwibridge/a.side.d"))) $bad

  New-Item -ItemType Directory -Force -Path (Join-Path $home1 "to/three") | Out-Null
  New-Item -ItemType Junction -Path (Join-Path $home1 "to/three/tool-results") -Target (Join-Path $home1 "outside") | Out-Null
  $through = Invoke-Side @{ op = "unpack"; path = "to/three"; archive = ".kiwibridge/a.side"; files = $files }
  Test-Case "não grava através de um atalho" ($through.Code -eq 9 -and -not (Test-Path (Join-Path $home1 "outside/b1.txt")) -and -not (Test-Path (Join-Path $home1 ".kiwibridge/a.side.d"))) $through

  $cleared = Invoke-Side @{ op = "clear"; path = "from/one"; files = $files }
  Test-Case "apaga só o que a lista diz, e deixa o atalho e o que ele aponta" ($cleared.Code -eq 0 -and (Test-Path $secret) -and (Test-Path (Join-Path $root "atalho")) -and -not (Test-Path (Join-Path $root "tool-results")) -and -not (Test-Path (Join-Path $root "vazio.txt"))) $cleared
  [System.IO.File]::WriteAllText((Join-Path $home1 "to/one/vazio.txt"), "mudou")
  $here = @($arrived | Where-Object { $_.path -eq "so-aqui.txt" })[0].sha
  $kept = Invoke-Side @{ op = "clear"; path = "to/one"; files = $files }
  Test-Case "um arquivo que mudou depois da cópia fica" ($kept.Code -eq 0 -and (Test-Path (Join-Path $home1 "to/one/vazio.txt")) -and -not (Test-Path (Join-Path $home1 "to/one/tool-results"))) $kept
  [System.IO.File]::WriteAllBytes((Join-Path $home1 "to/one/vazio.txt"), (New-Object byte[] 0))
  $gone = Invoke-Side @{ op = "unpack"; path = "to/four"; archive = ".kiwibridge/none.side"; files = $files }
  Test-Case "um erro a meio não deixa pedaços" ($gone.Code -ne 0 -and -not (Test-Path (Join-Path $home1 ".kiwibridge/none.side.d"))) $gone
  $whole = Invoke-Side @{ op = "clear"; path = "to/one"; files = @($files) + @(@{ path = "so-aqui.txt"; size = 4; sha = $here }) }
  Test-Case "sem nada dentro, a pasta também sai" ($whole.Code -eq 0 -and -not (Test-Path (Join-Path $home1 "to/one"))) $whole
}
finally {
  foreach ($junction in @((Join-Path $root "atalho"), (Join-Path $home1 "to/three/tool-results"))) {
    if (Test-Path -LiteralPath $junction) { [System.IO.Directory]::Delete($junction) }
  }
  if (Test-Path -LiteralPath $home1) { Remove-Item -LiteralPath $home1 -Recurse -Force }
}
if ($failed -gt 0) { throw "test-windows-side: $failed caso(s) falharam." }
Write-Output "test-windows-side: os resultados guardados vão e voltam iguais no PowerShell do Windows."
