import Foundation

@testable import BridgeCore

struct ProofMac: EloMac {
    let bridgeVersion = "kb-prova"
    let parkWait: Duration = .seconds(60)
    let ours: Ours
    let data: URL

    func host() async -> MacHostState { MacHost.current() }
    func sessions() async -> BackgroundSessionList {
        let mine = Set(await ours.agents.map(\.shortID))
        guard let listed = try? await ours.list(.mac) else { return BackgroundSessionList(device: .mac, problem: "não li a lista") }
        return BackgroundSessionList(device: .mac, sessions: listed.filter { $0.shortID.map(mine.contains) ?? false })
    }
    func seats() async -> ChannelSeats? { nil }
    func history() async -> GameHistory { GameHistory(sessions: []) }
    func settings() async -> MacSettings { MacSettings(liveCrossing: false, stayHere: [], projectFolders: [:]) }
    func stuck() async -> [CrossingRecord] { [] }
}

struct OnlyOurs: EloSessions {
    let live: LiveEloSessions
    let ours: Ours

    func presets() async -> [Preset] { await live.presets() }

    private func refusal(_ command: Elo.Command) async -> Elo.Failure? {
        let sessionID: String
        switch command {
        case .sessionStart: return nil
        case .sessionStop(let id): sessionID = id
        case .sessionMessage(let said): sessionID = said.session
        default: return .notServed
        }
        do {
            if case .sessionStop = command { try await ours.mayStop(sessionID) } else { try await ours.mine(sessionID) }
        } catch { return Elo.Failure(.notAllowed, "\(error)") }
        return nil
    }

    func check(_ command: Elo.Command) async -> Result<Elo.Checked, Elo.Failure> {
        if let refusal = await refusal(command) { return .failure(refusal) }
        return await live.check(command)
    }

    func run(_ command: Elo.Command, approved: Elo.Checked) async -> Result<EloOut.SessionDone, Elo.Failure> {
        if let refusal = await refusal(command) { return .failure(refusal) }
        let done = await live.run(command, approved: approved)
        guard case .sessionStart = command, case .success(let started) = done, let shortID = started.shortID else { return done }
        do { _ = try await ours.adopt(shortID, on: .mac) } catch { return .failure(Elo.Failure(.failed, "\(error)")) }
        return done
    }
}

struct LinkProof {
    let world: World

    func run() async throws -> [String] {
        let keyed = await world.publicKey()
        let key = keyed.stdout.split(whereSeparator: \.isNewline).last.map(String.init) ?? ""
        try check(keyed.succeeded && Data(base64Encoded: key) != nil, "o kb-prova do Windows não deu a chave de teste: \(keyed.stderr)")
        let keys = EloKeyStore(url: world.data.appending(path: "chaves-do-elo.json"))
        try keys.add(EloKey(name: "kb-prova", publicKey: key, addedAt: Date()))
        let presets = PresetStore(url: world.data.appending(path: "presets.json"))
        try presets.save(World.preset(openFromOutside: true))
        let mac = world.mac
        let data = world.data
        let live = LiveEloSessions(
            presetStore: presets, folders: ProjectFoldersStore(url: data.appending(path: "projetos.json")),
            opened: OpenedPresets(url: data.appending(path: "presets-abertos.json")),
            standard: DefaultFolderStore(url: data.appending(path: "pasta-padrao.json"), home: data),
            used: OpenedFolders(url: data.appending(path: "pastas-usadas.json")), trust: ClaudeTrust(url: data.appending(path: "confianca.json")),
            background: { mac })
        let ours = world.ours
        let link = EloLink(transport: world.transport) {
            EloConversation(mac: ProofMac(ours: ours, data: data), sessions: OnlyOurs(live: live, ours: ours), keys: keys)
        }
        guard let pipe = await world.transport.connect() else { throw ProofFailure("não abri o kb-prova do Windows") }
        _ = await link.serve(pipe)
        pipe.close()
        return try await world.linkResult().split(whereSeparator: \.isNewline).map(String.init)
    }
}
