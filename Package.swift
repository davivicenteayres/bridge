// swift-tools-version: 6.2
import PackageDescription

let package = Package(
    name: "KiwiBridge",
    platforms: [.macOS(.v26)],
    products: [
        .library(name: "BridgeCore", targets: ["BridgeCore"]),
        .executable(name: "kb-status", targets: ["kb-status"]),
        .executable(name: "kb-mode", targets: ["kb-mode"]),
        .executable(name: "kb-agents", targets: ["kb-agents"]),
        .executable(name: "KiwiBridge", targets: ["KiwiBridge"]),
    ],
    targets: [
        .target(name: "BridgeCore"),
        .executableTarget(name: "kb-status", dependencies: ["BridgeCore"]),
        .executableTarget(name: "kb-mode", dependencies: ["BridgeCore"]),
        .executableTarget(name: "kb-agents", dependencies: ["BridgeCore"]),
        .executableTarget(name: "KiwiBridge", dependencies: ["BridgeCore"]),
        .executableTarget(name: "kb-signal-probe", dependencies: ["BridgeCore"], path: "Tests/SignalProbe"),
        .executableTarget(name: "kb-prova", dependencies: ["BridgeCore", "TestSupport"], path: "Tests/Prova"),
        .target(name: "TestSupport", path: "Tests/TestSupport"),
        .testTarget(name: "KiwiBridgeTests", dependencies: ["KiwiBridge", "BridgeCore"]),
        .testTarget(name: "BridgeCoreTests", dependencies: ["BridgeCore", "kb-signal-probe", "TestSupport"]),
    ]
)
