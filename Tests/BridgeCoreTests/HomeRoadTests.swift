import Foundation
import Testing

@testable import BridgeCore

@Suite("Esquecer o Windows de casa fecha o ssh da Bridge, e só o da Bridge")
struct HomeRoadTests {
    private static let repo = URL(filePath: #filePath)
        .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
    private let machine = HostMachine(String(repeating: "07", count: 32))

    private func road() -> HomeRoad {
        HomeRoad(url: URL.temporaryDirectory.appending(path: "home-road-\(UUID().uuidString)/home-road.json"))
    }

    private func written(_ text: String) throws -> HomeRoad {
        let road = road()
        try FileManager.default.createDirectory(at: road.url.deletingLastPathComponent(), withIntermediateDirectories: true)
        try Data(text.utf8).write(to: road.url)
        return road
    }

    @Test("sem arquivo usa; fechado, estragado ou ilegível, não usa")
    func onlyACleanAnswerOpensIt() throws {
        let road = road()
        #expect(road.isOpen)
        try road.ends(#require(machine), home: machine, name: "Torre", by: .them)
        #expect(!road.isOpen && road.kept?.machine == machine?.text && road.kept?.tells == true)
        #expect(!HomeRoad(url: road.url).isOpen)
        try road.stopTelling()
        #expect(!road.isOpen && road.kept?.tells == false && road.kept?.name == "Torre")
        try road.reopen()
        #expect(road.isOpen && road.kept?.machine == machine?.text)
        for text in ["", "{", "{}", "[]", #"{"isClosed":"no"}"#, #"{"isClosed":true,"tells":false}"#] {
            #expect(try !written(text).isOpen, "\(text)")
        }
        let locked = self.road()
        try locked.reopen()
        #expect(locked.isOpen)
        try FileManager.default.setAttributes([.posixPermissions: 0], ofItemAtPath: locked.url.path)
        #expect(!locked.isOpen)
    }

    @Test("fechado, nenhum caminho chega ao ssh nem ao scp")
    func nothingRunsWhileClosed() async throws {
        let road = road()
        var config = BridgeConfig()
        config.road = road
        let runner = FakeRunner(["windows": CommandResult(exitCode: 0)])
        let bridge = WindowsBridge(config: config, runner: runner)
        _ = await bridge.ssh("windows", "exit")
        #expect(runner.recorded.count == 1)

        try road.ends(#require(machine), home: machine, name: nil, by: .us)
        let status = await bridge.status()
        #expect(status.windows == .unreachable && status.problems == [HomeRoad.closedLine])
        #expect(await bridge.ssh("windows", "exit").exitCode == WindowsBridge.sshConnectionFailed)
        #expect(await WindowsFiles(bridge: bridge).scp(from: "a", to: "windows:b").exitCode == WindowsBridge.sshConnectionFailed)
        #expect(runner.recorded.count == 1)
        #expect(await ProcessEloTransport.ssh(config).connect() == nil)
        let message = AgentMessage.windowsCommand(["a"], folder: "C:\\x", bridge: config)
        let accept = AutoAccept.windowsCommand(for: .trustFolder, folder: "C:\\x", bridge: config)
        #expect(message?.first == "/usr/bin/false" && accept.first == "/usr/bin/false")
    }

    private func sources() throws -> [(name: String, text: String)] {
        let files = try #require(FileManager.default.enumerator(at: Self.repo.appending(path: "Sources"), includingPropertiesForKeys: nil))
        return try files.compactMap { $0 as? URL }.filter { $0.pathExtension == "swift" }
            .map { ($0.lastPathComponent, try String(contentsOf: $0, encoding: .utf8)) }
    }

    @Test("só a porta conhece o caminho do ssh, e só ela o entrega")
    func onlyTheRoadKnowsTheWay() throws {
        let all = try sources()
        #expect(all.count > 100)
        #expect(all.filter { $0.text.contains(/bin\/(ssh|scp|sftp)\b/) }.map(\.name) == ["HomeRoad.swift"])
        #expect(all.filter { $0.text.contains(/HomeRoad\.(ssh|scp)\b/) }.map(\.name).sorted() == ["EloLink.swift", "WindowsBridge.swift"])
        #expect(all.filter { $0.text.contains(/"(ssh|scp|sftp) -/) }.isEmpty)
    }

    @Test("a Bridge nunca mexe no acesso ssh que a pessoa configurou")
    func thePersonsAccessIsNeverTouched() throws {
        for (name, text) in try sources() {
            #expect(!text.contains("administrators_authorized_keys") && !text.contains("authorized_keys"), "\(name)")
            #expect(!text.contains(/\.ssh(\/|"|\\)/), "\(name)")
            #expect(!text.contains("ssh-keygen") && !text.contains("ssh-add") && !text.contains("ssh-copy-id"), "\(name)")
        }
    }
}
