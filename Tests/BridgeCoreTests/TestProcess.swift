import Foundation
import Synchronization

struct Ran: Sendable {
    var status: Int32
    var out: String
    var err: String
}

enum TestProcess {
    static func run(
        _ executable: String, _ arguments: [String], in directory: String? = nil,
        environment: [String: String]? = nil, errorsIntoOut: Bool = false
    ) async throws -> Ran {
        try await withCheckedThrowingContinuation { continuation in
            DispatchQueue.global(qos: .userInitiated).async {
                continuation.resume(
                    with: Result {
                        try runBlocking(
                            executable, arguments, in: directory, environment: environment,
                            errorsIntoOut: errorsIntoOut)
                    })
            }
        }
    }

    private static func runBlocking(
        _ executable: String, _ arguments: [String], in directory: String?,
        environment: [String: String]?, errorsIntoOut: Bool
    ) throws -> Ran {
        let p = Process()
        p.executableURL = URL(fileURLWithPath: executable)
        p.arguments = arguments
        if let directory { p.currentDirectoryURL = URL(fileURLWithPath: directory) }
        if let environment { p.environment = environment }
        let out = Pipe()
        let err = errorsIntoOut ? out : Pipe()
        p.standardOutput = out
        p.standardError = err
        p.standardInput = FileHandle.nullDevice
        try p.run()

        let errData = Mutex(Data())
        let group = DispatchGroup()
        if !errorsIntoOut {
            group.enter()
            DispatchQueue.global().async {
                let data = err.fileHandleForReading.readDataToEndOfFile()
                errData.withLock { $0 = data }
                group.leave()
            }
        }
        let outData = out.fileHandleForReading.readDataToEndOfFile()
        group.wait()
        p.waitUntilExit()
        return Ran(
            status: p.terminationStatus,
            out: String(decoding: outData, as: UTF8.self),
            err: errData.withLock { String(decoding: $0, as: UTF8.self) })
    }
}
