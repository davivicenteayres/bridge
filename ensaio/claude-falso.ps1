$ErrorActionPreference = 'Stop'
$bin = Join-Path $env:USERPROFILE '.local\bin'
New-Item -ItemType Directory -Force $bin | Out-Null
$code = @'
using System;
using System.Text;
public static class Falso {
  public static int Main(string[] args) {
    foreach (string a in args) Console.WriteLine("arg=" + Convert.ToBase64String(Encoding.UTF8.GetBytes(a)));
    return 0;
  }
}
'@
Add-Type -TypeDefinition $code -OutputAssembly (Join-Path $bin 'claude.exe') -OutputType ConsoleApplication
