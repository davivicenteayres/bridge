public func windowsArgv(_ commandLine: String) -> [String] {
    var args: [String] = []
    var current = ""
    var inQuotes = false
    var hasArg = false
    var chars = Array(commandLine)[...]
    while let c = chars.first {
        if c == "\\" {
            var n = 0
            while chars.first == "\\" {
                n += 1
                chars = chars.dropFirst()
            }
            if chars.first == "\"" {
                current += String(repeating: "\\", count: n / 2)
                if n % 2 == 1 {
                    current += "\""
                    chars = chars.dropFirst()
                }
            } else {
                current += String(repeating: "\\", count: n)
            }
            hasArg = true
            continue
        }
        chars = chars.dropFirst()
        if c == "\"" {
            inQuotes.toggle()
            hasArg = true
        } else if (c == " " || c == "\t") && !inQuotes {
            if hasArg { args.append(current) }
            current = ""
            hasArg = false
        } else {
            current.append(c)
            hasArg = true
        }
    }
    if hasArg { args.append(current) }
    return args
}
