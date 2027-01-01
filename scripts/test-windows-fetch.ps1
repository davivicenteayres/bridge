$ErrorActionPreference = "Stop"
$failed = 0
$source = [System.IO.File]::ReadAllText((Join-Path $PSScriptRoot "../Sources/BridgeCore/WindowsCommands.swift")) -replace "`r`n", "`n"
$mark = 'static let script = """' + "`n"
$start = $source.IndexOf($mark) + $mark.Length
$script = (($source.Substring($start, $source.IndexOf('"""', $start) - $start) -split "`n") -replace '^ {8}', '') -join "`n"
$script = $script.Replace('\\', '\')
$encoded = [Convert]::ToBase64String([System.Text.Encoding]::Unicode.GetBytes("`$ProgressPreference='SilentlyContinue'`n" + $script))
$home1 = Join-Path ([System.IO.Path]::GetTempPath()) "bridge-fetch-$PID"
$here = Join-Path $home1 "here"
$there = Join-Path $home1 "there"
$bundle = Join-Path $home1 ".kiwibridge/b.bundle"
$realProfile = $env:USERPROFILE
$ref = "refs/kiwibridge/chegada/one"

function Test-Case([string]$What, [bool]$Ok, $Said) {
  if ($Ok) { return }
  Write-Output "  - $What. Disse: $($Said | ConvertTo-Json -Compress -Depth 4)"
  $script:failed++
}

function Invoke-Repo([string]$In) {
  $said = & git.exe -C $In -c user.name=dev -c user.email=dev@example.invalid -c core.autocrlf=false @args
  if ($LASTEXITCODE -ne 0) { throw "git $args saiu com $LASTEXITCODE" }
  return $said
}

function Invoke-Fetch {
  $job = @{ op = "fetch"; dir = $there; bundle = ".kiwibridge/b.bundle"; branch = "x"; ref = $ref }
  $line = [Convert]::ToBase64String([System.Text.Encoding]::UTF8.GetBytes(($job | ConvertTo-Json -Compress)))
  $env:USERPROFILE = $home1
  try { $said = @($line | & powershell.exe -NoProfile -NonInteractive -OutputFormat Text -EncodedCommand $encoded 2>&1 | ForEach-Object { "$_" }) }
  finally { $env:USERPROFILE = $realProfile }
  return @{ Code = $LASTEXITCODE; Lines = $said }
}

function Test-Refused([string]$What, [string]$Why) {
  $said = Invoke-Fetch
  $kept = @(Invoke-Repo $there for-each-ref refs/kiwibridge)
  Test-Case $What ($said.Code -eq 5 -and ($said.Lines -join " ") -like "*$Why*" -and $kept.Count -eq 0 -and -not (Test-Path "$bundle.checked")) $said
}

try {
  Write-Output "test-windows-fetch: $(git.exe --version)"
  New-Item -ItemType Directory -Force -Path $here, (Split-Path $bundle) | Out-Null
  Invoke-Repo $here init -q -b main
  [System.IO.File]::WriteAllText((Join-Path $here "a.txt"), ((1..4000 | ForEach-Object { "line $_" }) -join "`n"))
  Invoke-Repo $here add -A
  Invoke-Repo $here commit -q -m one
  Invoke-Repo $home1 clone -q $here $there
  $base = Invoke-Repo $here rev-parse HEAD
  $blob = Invoke-Repo $here rev-parse HEAD:a.txt
  $sha = [byte[]](0..19 | ForEach-Object { [Convert]::ToByte($blob.Substring($_ * 2, 2), 16) })
  foreach ($name in ".", "..", ".git", ".GIT", "git~1", "a/b", ".claude/settings.json") {
    $raw = Join-Path $home1 "raw"
    [System.IO.File]::WriteAllBytes($raw, [byte[]]([System.Text.Encoding]::ASCII.GetBytes("100644 $name`0") + $sha))
    $tree = Invoke-Repo $here hash-object -t tree -w --literally $raw
    $tip = Invoke-Repo $here commit-tree $tree -p $base -m bad
    Invoke-Repo $here update-ref refs/heads/x $tip
    Invoke-Repo $here bundle create -q $bundle refs/heads/x "^$base"
    Test-Refused "o nome '$name' é recusado" "o git recusou"
  }
  [System.IO.File]::AppendAllText((Join-Path $here "a.txt"), "`none more")
  Invoke-Repo $here add -A
  Invoke-Repo $here commit -q -m two
  $tip = Invoke-Repo $here rev-parse HEAD
  Invoke-Repo $here update-ref refs/heads/x $tip
  Invoke-Repo $here bundle create -q $bundle refs/heads/x "^$base"
  $whole = [System.IO.File]::ReadAllBytes($bundle)
  $blank = [System.Text.Encoding]::GetEncoding(28591).GetString($whole).IndexOf("`n`n", [StringComparison]::Ordinal)
  [System.IO.File]::WriteAllBytes($bundle, [byte[]]$whole[0..$blank])
  Test-Refused "um cabeçalho cortado é recusado" "a Bridge"
  [System.IO.File]::WriteAllBytes($bundle, [byte[]]($whole[0..$blank] + $whole[($blank + 2)..($whole.Length - 1)]))
  Test-Refused "sem a linha vazia é recusado" "a Bridge"
  [System.IO.File]::WriteAllBytes($bundle, [byte[]]$whole[0..($whole.Length - 30)])
  Test-Refused "um pacote cortado é recusado" "o git recusou"
  [System.IO.File]::WriteAllBytes($bundle, $whole)
  $said = Invoke-Fetch
  Test-Case "um bom, apoiado no que já lá está, entra" ($said.Code -eq 0 -and (Invoke-Repo $there rev-parse $ref) -eq $tip -and -not (Test-Path "$bundle.checked")) $said
}
finally {
  if (Test-Path -LiteralPath $home1) { Remove-Item -LiteralPath $home1 -Recurse -Force }
}
if ($failed -gt 0) { throw "test-windows-fetch: $failed caso(s) falharam." }
Write-Output "test-windows-fetch: o código que chega ao Windows é conferido antes de entrar."
