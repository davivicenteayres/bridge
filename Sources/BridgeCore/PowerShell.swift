import Foundation

/// Runs PowerShell on the Windows side without fighting over quotes, like `_win_ps` in the `win` shell function.
enum PowerShell {
    /// The full command line for `ssh windows`: the script goes base64 UTF-16LE in `-EncodedCommand`,
    /// with progress bars off so PowerShell doesn't print CLIXML.
    static func commandLine(_ script: String) -> String {
        "powershell -NoProfile -NonInteractive -OutputFormat Text -EncodedCommand \(encode(script))"
    }

    static func encode(_ script: String) -> String {
        let full = "$ProgressPreference='SilentlyContinue'\n" + script
        // `data(using: .utf16LittleEndian)` writes no BOM, which is what -EncodedCommand wants.
        return full.data(using: .utf16LittleEndian)!.base64EncodedString()
    }

    /// The lines of PowerShell output: CRLF and NUL removed, empty and CLIXML lines dropped.
    static func lines(_ output: String) -> [String] {
        output
            .replacingOccurrences(of: "\0", with: "")
            .split(whereSeparator: \.isNewline)
            .map { $0.trimmingCharacters(in: .whitespaces) }
            .filter { !$0.isEmpty && !$0.hasPrefix("#< CLIXML") && !$0.hasPrefix("<Objs") }
    }

    /// `key=value` lines into a dictionary; the first `=` splits.
    static func keyValues(_ output: String) -> [String: String] {
        var result: [String: String] = [:]
        for line in lines(output) {
            guard let eq = line.firstIndex(of: "=") else { continue }
            result[String(line[..<eq])] = String(line[line.index(after: eq)...])
        }
        return result
    }
}
