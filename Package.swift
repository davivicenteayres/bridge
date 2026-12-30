// swift-tools-version: 6.2
import PackageDescription

let package = Package(
    name: "KiwiBridge",
    platforms: [.macOS(.v26)],
    products: [
        .library(name: "BridgeCore", targets: ["BridgeCore"]),
        .library(name: "BuildGate", targets: ["BuildGate"]),
        .executable(name: "kb-status", targets: ["kb-status"]),
        .executable(name: "kb-mode", targets: ["kb-mode"]),
        .executable(name: "kb-agents", targets: ["kb-agents"]),
        .executable(name: "KiwiBridge", targets: ["KiwiBridge"]),
        .executable(name: "kb-gate", targets: ["kb-gate"]),
        .executable(name: "kb-run-build", targets: ["kb-run-build"]),
    ],
    dependencies: [
        .package(path: "prototypes/kiwibridge-gate")
    ],
    targets: [
        .target(name: "BridgeCore"),
        .executableTarget(name: "kb-status", dependencies: ["BridgeCore"]),
        .executableTarget(name: "kb-mode", dependencies: ["BridgeCore"]),
        .executableTarget(name: "kb-agents", dependencies: ["BridgeCore"]),
        .executableTarget(name: "KiwiBridge", dependencies: ["BridgeCore", "BuildGate", "BuildGateCore"]),
        .executableTarget(name: "kb-signal-probe", dependencies: ["BridgeCore"], path: "Tests/SignalProbe"),
        .executableTarget(name: "kb-prova", dependencies: ["BridgeCore", "TestSupport"], path: "Tests/Prova"),
        .target(name: "TestSupport", path: "Tests/TestSupport"),
        .testTarget(name: "KiwiBridgeTests", dependencies: ["KiwiBridge", "BridgeCore", "BuildGate"]),
        .testTarget(name: "BridgeCoreTests", dependencies: ["BridgeCore", "kb-signal-probe", "TestSupport"]),

        .target(name: "BuildGateCore"),
        .target(
            name: "BuildGate",
            dependencies: [
                "BridgeCore", "BuildGateCore",
                .product(name: "KiwiBridgeGate", package: "kiwibridge-gate"),
            ]),
        .executableTarget(name: "kb-run-build", dependencies: ["BuildGateCore"]),
        .executableTarget(name: "kb-gate", dependencies: ["BuildGate", "BuildGateCore"]),
        .testTarget(
            name: "BuildGateTests",
            dependencies: [
                "BridgeCore", "BuildGate", "BuildGateCore", "TestSupport",
                .product(name: "KiwiBridgeGate", package: "kiwibridge-gate"),
            ]),
    ]
)
