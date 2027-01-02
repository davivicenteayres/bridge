$ErrorActionPreference = "Stop"
$failed = 0
$home1 = Join-Path ([System.IO.Path]::GetTempPath()) "bridge-kept-$PID"
$realProfile = $env:USERPROFILE

function Get-Script([string]$File, [string]$Mark) {
  $source = [System.IO.File]::ReadAllText((Join-Path $PSScriptRoot "../Sources/BridgeCore/$File")) -replace "`r`n", "`n"
  $found = $source.IndexOf($Mark)
  if ($found -lt 0) { throw "test-windows-kept: não achei '$Mark' no $File." }
  $start = $found + $Mark.Length
  $text = (($source.Substring($start, $source.IndexOf('"""', $start) - $start) -split "`n") -replace '^ {8}', '') -join "`n"
  $text = $text.Replace('\(prefix)', 'kb-kept:').Replace('\\', '\')
  return [Convert]::ToBase64String([System.Text.Encoding]::Unicode.GetBytes("`$ProgressPreference='SilentlyContinue'`n" + $text))
}

function Test-Case([string]$What, [bool]$Ok, $Said) {
  if ($Ok) { return }
  Write-Output "  - $What. Disse: $($Said | ConvertTo-Json -Compress -Depth 4)"
  $script:failed++
}

function Invoke-Script([string]$Encoded, [string]$Text) {
  $line = [Convert]::ToBase64String([System.Text.Encoding]::UTF8.GetBytes($Text))
  $env:USERPROFILE = $home1
  try { $said = @($line | & powershell.exe -NoProfile -NonInteractive -OutputFormat Text -EncodedCommand $Encoded 2>&1 | ForEach-Object { "$_" }) }
  finally { $env:USERPROFILE = $realProfile }
  return @{ Code = $LASTEXITCODE; Lines = $said }
}

function Save-State([string]$Id, [string]$Json) {
  $job = Join-Path $home1 ".claude/jobs/$Id"
  New-Item -ItemType Directory -Force -Path $job | Out-Null
  [System.IO.File]::WriteAllText((Join-Path $job "state.json"), $Json)
}

function Get-Kept($Said, [string]$Id) {
  $line = @($Said.Lines | Where-Object { $_ -like "kb-kept:$Id *" })
  if ($line.Count -ne 1) { return $null }
  $word = ($line[0] -split " ")[1]
  if ($word -eq "none") { return "none" }
  return [System.Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($word))
}

try {
  $kept = Get-Script "KeptOptions.swift" ('private static let windowsScript = """' + "`n")
  $accent = "s$([char]0xF3) leitura"
  Save-State "aaaaaaaa" "{`"respawnFlags`":[`"--model`",`"haiku`",`"--append-system-prompt`",`"$accent`"],`"providerEnv`":{`"KEY`":`"never-read`"}}"
  Save-State "bbbbbbbb" '{"respawnFlags":["--dangerously-skip-permissions"],"worktreePath":"C:\\x","worktreeBranch":null}'
  Save-State "cccccccc" '{"respawnFlags":[]}'
  Save-State "dddddddd" '{'
  Save-State "ffffffff" '{"state":"working","tempo":"blocked","needs":"approve Read: a.txt","updatedAt":"2027-01-02T05:40:40.636Z","detail":"lendo","output":"never-read","respawnFlags":[]}'
  $said = Invoke-Script $kept "aaaaaaaa,bbbbbbbb,cccccccc,dddddddd,eeeeeeee,ffffffff,../aaaaa"
  Test-Case "acaba bem mesmo com um arquivo estragado" ($said.Code -eq 0) $said
  Test-Case "as opções chegam inteiras, com acento" ((Get-Kept $said "aaaaaaaa") -ceq "{`"respawnFlags`":[`"--model`",`"haiku`",`"--append-system-prompt`",`"$accent`"]}") (Get-Kept $said "aaaaaaaa")
  Test-Case "uma opção só continua uma lista, e o worktree aparece" ((Get-Kept $said "bbbbbbbb") -ceq '{"respawnFlags":["--dangerously-skip-permissions"],"worktreePath":"C:\\x","worktreeBranch":null}') (Get-Kept $said "bbbbbbbb")
  Test-Case "nenhuma opção continua uma lista vazia" ((Get-Kept $said "cccccccc") -ceq '{"respawnFlags":[]}') (Get-Kept $said "cccccccc")
  $last = Get-Kept $said "ffffffff"
  Test-Case "de quem caiu, vem o último momento, e nada mais" (($last -like '*"tempo":"blocked"*') -and ($last -like '*"needs":"approve Read: a.txt"*') -and ($last -like '*"state":"working"*') -and ($last -like '*"detail":"lendo"*') -and ($last -notlike '*never-read*')) $last
  Test-Case "a hora chega como foi escrita" ($last -like '*"updatedAt":"2027-01-02T05:40:40.636Z"*') $last
  Test-Case "o que não se lê não é dito" ($null -eq (Get-Kept $said "dddddddd")) $said
  Test-Case "sem arquivo, diz que não há" ((Get-Kept $said "eeeeeeee") -ceq "none") $said
  Test-Case "um id estranho não é procurado, e sobram cinco respostas" ($said.Lines.Count -eq 5) $said

  $commands = Get-Script "WindowsCommands.swift" ('static let script = """' + "`n")
  $repo = Join-Path $home1 "repo"
  $far = Join-Path $home1 "far"
  foreach ($folder in @($repo, $far)) {
    & git init -q -b main $folder
    if ($LASTEXITCODE -ne 0) { throw "test-windows-kept: o git init falhou." }
  }
  [System.IO.File]::WriteAllText((Join-Path $repo "a.txt"), "um")
  & git -C $repo add a.txt
  & git -C $repo -c user.name=prova -c user.email=prova@example.com commit -q -m "um"
  if ($LASTEXITCODE -ne 0) { throw "test-windows-kept: o commit falhou." }
  $tip = (& git -C $repo rev-parse HEAD).Trim()

  $ran = Invoke-Script $commands (@{ op = "run"; exe = "git"; argline = "rev-parse HEAD"; dir = $repo } | ConvertTo-Json -Compress)
  Test-Case "o git corre na pasta pedida" ($ran.Code -eq 0 -and $ran.Lines -contains $tip) $ran
  $away = Invoke-Script $commands (@{ op = "run"; exe = "git"; argline = "status"; dir = (Join-Path $home1 "none") } | ConvertTo-Json -Compress)
  Test-Case "uma pasta que não existe dá 126" ($away.Code -eq 126) $away
  $packed = Invoke-Script $commands (@{ op = "bundle"; dir = $repo; branch = "main"; haves = @("0" * 40); out = ".kiwibridge/a.bundle" } | ConvertTo-Json -Compress)
  Test-Case "o código é empacotado" ($packed.Code -eq 0 -and $packed.Lines -contains "tip=$tip" -and $packed.Lines -contains "excluded=0") $packed
  $fetched = Invoke-Script $commands (@{ op = "fetch"; dir = $far; bundle = ".kiwibridge/a.bundle"; branch = "main"; ref = "refs/kiwibridge/in" } | ConvertTo-Json -Compress)
  $there = "$(& git -C $far rev-parse refs/kiwibridge/in)".Trim()
  Test-Case "e chega igual ao outro lado" ($fetched.Code -eq 0 -and $there -eq $tip) @($fetched, $there)
  $awake = Invoke-Script $commands (@{ op = "alive"; pid = $PID } | ConvertTo-Json -Compress)
  Test-Case "um processo ligado é dito ligado" ($awake.Code -eq 0 -and $awake.Lines -contains "alive=1") $awake
}
finally {
  if (Test-Path -LiteralPath $home1) { Remove-Item -LiteralPath $home1 -Recurse -Force }
}
if ($failed -gt 0) { throw "test-windows-kept: $failed caso(s) falharam." }
Write-Output "test-windows-kept: as opções guardadas e o git do Windows leem-se certo no PowerShell do Windows."
$global:LASTEXITCODE = 0
