import Foundation

enum PowerShell {
    static func commandLine(_ script: String) -> String {
        "powershell -NoProfile -NonInteractive -OutputFormat Text -EncodedCommand \(encode(script)); \(exitLine)"
    }

    static let singleQuotes: Set<Unicode.Scalar> = ["'", "\u{2018}", "\u{2019}", "\u{201A}", "\u{201B}"]

    static func singleQuoted(_ text: String) -> String {
        var quoted = String.UnicodeScalarView()
        quoted.append("'")
        for scalar in text.unicodeScalars {
            quoted.append(scalar)
            if singleQuotes.contains(scalar) { quoted.append(scalar) }
        }
        quoted.append("'")
        return String(quoted)
    }

    static let exitLine = "if ($LASTEXITCODE -eq 255) { exit 254 }; exit $LASTEXITCODE"

    static func encode(_ script: String) -> String {
        let full = "$ProgressPreference='SilentlyContinue'\n" + script
        return full.data(using: .utf16LittleEndian)!.base64EncodedString()
    }

    static func lines(_ output: String) -> [String] {
        output
            .replacingOccurrences(of: "\0", with: "")
            .split(whereSeparator: \.isNewline)
            .map { $0.trimmingCharacters(in: .whitespaces) }
            .filter { !$0.isEmpty && !$0.hasPrefix("#< CLIXML") && !$0.hasPrefix("<Objs") }
    }

    static func keyValues(_ output: String) -> [String: String] {
        var result: [String: String] = [:]
        for line in lines(output) {
            guard let eq = line.firstIndex(of: "=") else { continue }
            result[String(line[..<eq])] = String(line[line.index(after: eq)...])
        }
        return result
    }
}
