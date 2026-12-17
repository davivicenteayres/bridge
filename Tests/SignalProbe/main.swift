import BridgeCore
import Foundation

let folder = URL(fileURLWithPath: CommandLine.arguments[1], isDirectory: true)
BridgeLog.start(BridgeLog(file: LogFile(folder: folder), toSystem: false))
let marker = AppRunMarker(folder: folder)
_ = marker.opened(pid: getpid())
let sources = ExitSignals.watch(marker: marker)
DispatchQueue.global().asyncAfter(deadline: .now() + 10) { exit(3) }
kill(getpid(), SIGTERM)
dispatchMain()
