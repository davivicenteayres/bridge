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
        .package(path: "prototypes/kiwibridge-gate"),
    ],
    targets: [
        .target(name: "BridgeCore"),
        .executableTarget(name: "kb-status", dependencies: ["BridgeCore"]),
        .executableTarget(name: "kb-mode", dependencies: ["BridgeCore"]),
        .executableTarget(name: "kb-agents", dependencies: ["BridgeCore"]),
        .executableTarget(name: "KiwiBridge", dependencies: ["BridgeCore", "BuildGate", "BuildGateCore"]),
        .testTarget(name: "BridgeCoreTests", dependencies: ["BridgeCore"]),

        // Build requests with Touch ID (T356). BuildGateCore is all that runs as `kiwibuild`, so it
        // stays small: no Touch ID, no kiwi, nothing of the app.
        .target(name: "BuildGateCore"),
        .target(name: "BuildGate", dependencies: [
            "BuildGateCore",
            .product(name: "KiwiBridgeGate", package: "kiwibridge-gate"),
        ]),
        .executableTarget(name: "kb-run-build", dependencies: ["BuildGateCore"]),
        .executableTarget(name: "kb-gate", dependencies: ["BuildGate", "BuildGateCore"]),
        .testTarget(name: "BuildGateTests", dependencies: [
            "BuildGate", "BuildGateCore", .product(name: "KiwiBridgeGate", package: "kiwibridge-gate"),
        ]),
    ]
)
