// swift-tools-version: 6.2
import PackageDescription

let package = Package(
    name: "KiwiBridge",
    platforms: [.macOS(.v26)],
    products: [
        .library(name: "BridgeCore", targets: ["BridgeCore"]),
        .executable(name: "kb-status", targets: ["kb-status"]),
    ],
    targets: [
        .target(name: "BridgeCore"),
        .executableTarget(name: "kb-status", dependencies: ["BridgeCore"]),
        .testTarget(name: "BridgeCoreTests", dependencies: ["BridgeCore"]),
    ]
)
