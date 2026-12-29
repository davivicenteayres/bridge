param([string]$Got, [string]$Mode, [string]$Text)
if ([Console]::IsInputRedirected -or [Console]::IsOutputRedirected) { exit 9 }
[IO.File]::WriteAllText($Got, $Text, (New-Object Text.UTF8Encoding $false))
switch ($Mode) {
  'sent' {
    [Console]::WriteLine('Sent your prompt to the background session (4c86d518); opening it')
    Start-Sleep -Seconds 60
  }
  'other' {
    [Console]::WriteLine('Sent your prompt to the background session (00000000); opening it')
    Start-Sleep -Seconds 60
  }
  'question' {
    [Console]::WriteLine('Your prompt was not sent to it: it is waiting on your answer to a')
    [Console]::WriteLine('question.')
    exit 1
  }
  'hang' {
    [Console]::WriteLine('carregando')
    Start-Sleep -Seconds 60
  }
}
