// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "kiwibridge-gate",
    platforms: [.macOS(.v15)],
    products: [
        .library(name: "KiwiBridgeGate", targets: ["KiwiBridgeGate"]),
        .executable(name: "kiwibridge-gate", targets: ["kiwibridge-gate"]),
    ],
    targets: [
        .target(name: "KiwiBridgeGate"),
        .executableTarget(name: "kiwibridge-gate", dependencies: ["KiwiBridgeGate"]),
        .testTarget(name: "KiwiBridgeGateTests", dependencies: ["KiwiBridgeGate"]),
    ]
)
