using System;
using System.Diagnostics;
using System.IO;
using System.Security;
using System.Text;
using System.Threading;

static class Person {
  static string Quoted(string word) {
    if (word.Length > 0 && word.IndexOfAny(new[] { ' ', '\t', '\n', '"' }) < 0) return word;
    var said = new StringBuilder("\"");
    var bars = 0;
    foreach (var letter in word) {
      if (letter == '\\') { bars++; continue; }
      said.Append('\\', letter == '"' ? bars * 2 + 1 : bars).Append(letter);
      bars = 0;
    }
    return said.Append('\\', bars * 2).Append('"').ToString();
  }

  static Thread Carry(Stream from, Stream to, bool closes) {
    var carries = new Thread(() => {
      var piece = new byte[65536];
      try {
        int count;
        while ((count = from.Read(piece, 0, piece.Length)) > 0) { to.Write(piece, 0, count); to.Flush(); }
      }
      catch (IOException) { }
      if (closes) { try { to.Close(); } catch (IOException) { } }
    });
    carries.IsBackground = true;
    carries.Start();
    return carries;
  }

  static int Main(string[] words) {
    var here = AppDomain.CurrentDomain.BaseDirectory;
    var secret = new SecureString();
    foreach (var letter in File.ReadAllText(Path.Combine(here, "secret.txt")).Trim()) secret.AppendChar(letter);
    var first = 2 + int.Parse(words[1]);
    var line = new StringBuilder();
    for (var at = first + 1; at < words.Length; at++) line.Append(at > first + 1 ? " " : "").Append(Quoted(words[at]));
    var asks = new ProcessStartInfo(words[first], line.ToString()) {
      WorkingDirectory = words[0], UseShellExecute = false, CreateNoWindow = true, LoadUserProfile = true,
      UserName = "kb-person", Domain = Environment.MachineName, Password = secret,
      RedirectStandardInput = true, RedirectStandardOutput = true, RedirectStandardError = true
    };
    for (var at = 2; at < first; at++) {
      var cut = words[at].IndexOf('=');
      asks.EnvironmentVariables[words[at].Substring(0, cut)] = words[at].Substring(cut + 1);
    }
    using (var program = Process.Start(asks)) {
      Carry(Console.OpenStandardInput(), program.StandardInput.BaseStream, true);
      var hears = Carry(program.StandardOutput.BaseStream, Console.OpenStandardOutput(), false);
      var errs = Carry(program.StandardError.BaseStream, Console.OpenStandardError(), false);
      program.WaitForExit();
      hears.Join();
      errs.Join();
      return program.ExitCode;
    }
  }
}
