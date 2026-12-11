import Foundation
import KiwiBridgeGate

let outcome = await Gate().run(arguments: Array(CommandLine.arguments.dropFirst())) {
    let data = FileHandle.standardInput.readDataToEndOfFile()
    return String(data: data, encoding: .utf8)
}

FileHandle.standardOutput.write(Data(outcome.stdout.utf8))
FileHandle.standardError.write(Data(outcome.stderr.utf8))
exit(outcome.exitCode.rawValue)
