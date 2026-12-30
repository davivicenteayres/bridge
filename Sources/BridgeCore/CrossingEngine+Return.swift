import Foundation

extension CrossingEngine {
    static let dyingTime: Duration = .seconds(10)
    static let dyingPoll: Duration = .milliseconds(500)

    public func sendBack(_ sessionID: String, onEvent: (@Sendable (ReturnEvent) -> Void)? = nil) async -> Result<CrossingRecord, CrossingError> {
        let onEvent = CrossingLog.loggedReturn(store.load(sessionID)?.agent.handle ?? sessionID, onEvent)
        guard !busy.contains(sessionID), var record = store.load(sessionID) else {
            let error = CrossingError.refused(
                busy.contains(sessionID) ? "Esse agente já está mudando de computador." : "Esse agente não veio do Windows pela Ponte: não há o que devolver.",
                twin: false)
            onEvent?(.stayed(error, undoProblems: []))
            return .failure(error)
        }
        busy.insert(sessionID)
        defer { busy.remove(sessionID) }
        do {
            let warnings = try await backward(&record, onEvent)
            onEvent?(.back(record, warnings: warnings))
            return .success(record)
        } catch {
            // Its own task, as in `cross`: a cancelled one would kill the undo's commands.
            let snapshot = record
            let problems = await Task { await self.undoBack(snapshot, onEvent) }.value
            onEvent?(.stayed(error, undoProblems: problems))
            return .failure(error)
        }
    }

    private func backward(_ r: inout CrossingRecord, _ onEvent: (@Sendable (ReturnEvent) -> Void)?) async throws(CrossingError) -> [String] {
        let home = r.agent

        onEvent?(.step(.preflight))
        guard r.phase == .arrived else {
            throw .refused(
                r.phase == .crossing
                    ? "Esse agente ainda está atravessando pro Mac." : "Uma volta desse agente ficou no meio: abra a Bridge de novo pra ela ser desfeita.",
                twin: false)
        }
        if let problem = home.problem { throw .refused(problem, twin: false) }
        let list: StayHereList
        do { list = try stayHere() } catch let error as StayHereStore.LoadError {
            throw .refused(error.description, twin: false)
        } catch {
            throw .refused(StayHereStore.LoadError(why: error.localizedDescription).description, twin: false)
        }
        if let why = list.refusal(handle: home.handle, macFolder: home.macFolder) { throw .refused(why, twin: false) }
        if home.neverLeaves { throw .refused("O \(home.handle) está marcado \"nunca sai daqui\": ele fica neste Mac.", twin: false) }
        guard home.preset != nil else {
            throw .refused("Não sei com que preset o \(home.handle) rodava no Windows, então não consigo reabrir ele lá.", twin: false)
        }
        let token = r.seatToken
        if home.seat != nil, token == nil {
            throw .refused("O diário da travessia não tem o token do assento do Windows: sem ele, o \(home.handle) não volta ao canal lá.", twin: false)
        }
        var going = r
        going.back = WayBack(startedAt: now())
        going.back!.joined = try await ops.joinedSeat(home)
        let a = going.traveller
        if let problem = a.problem { throw .refused(problem, twin: false) }
        if a.seat != nil {
            let versions = try await ops.kiwiVersions()
            if let why = Self.versionProblem(windows: versions.windows, mac: versions.mac) { throw .refused(why, twin: false) }
        }
        try await ops.returnPreflight(going)
        if try await ops.joinedSeat(home) != going.back!.joined {
            throw .refused("O \(home.handle) entrou ou saiu de um canal agora há pouco. Tente de novo.", twin: false)
        }

        r = going
        r.phase = .returning
        r.back!.done.append(.preflight)
        do { try store.save(r) } catch {
            r.phase = .arrived
            r.back = nil
            throw .failedBack(.preflight, "não consegui guardar o diário da volta: \(error.localizedDescription)")
        }
        onEvent?(.stepDone(.preflight))

        try await backStep(.stopOnMac, &r, onEvent) { r in
            if a.seat != nil { r.back!.macSeatToken = try await self.ops.holdSeatOnMac(a) }
            r.back!.pauseAsked = true
            try? self.store.save(r)
            try await self.ops.pauseOnMac(r)
        }
        try await backStep(.commitWork, &r, onEvent) { r in r.back!.code = try await self.ops.commitOnMac(a) }
        try await backStep(.sendCode, &r, onEvent) { r in r.back!.windowsCheckout = try await self.ops.sendCode(a, r.back!.code!) }
        for name in [ReturnStep.moveConversation, .moveKey, .moveCursor] {
            try await backStep(name, &r, onEvent) { r in
                for file in r.backFiles where name.kinds.contains(file.kind) {
                    if try await self.ops.sendToWindows(file) { r.back!.moved.append(file.kind) }
                    try? self.store.save(r)
                }
            }
        }
        try await backStep(.bindSeat, &r, onEvent) { _ in if let token { try await self.ops.giveSeatBack(a, token: token) } }
        try await backStep(.startOnWindows, &r, onEvent) { _ in
            try await self.ops.startOnWindows(a)
            if a.joinedOnMac { try await self.waitForWindowsSeat(a) }
        }

        return await finishBack(r, onEvent)
    }

    private func finishBack(_ r: CrossingRecord, _ onEvent: (@Sendable (ReturnEvent) -> Void)?) async -> [String] {
        onEvent?(.step(.cleanUp))
        let warnings = await ops.finishReturn(r.traveller, r.back?.code ?? CodeSnapshot(branch: "", base: ""))
        store.delete(r.agent.sessionID)
        updateSleep()
        onEvent?(.stepDone(.cleanUp))
        return warnings
    }

    private func backStep(
        _ name: ReturnStep, _ r: inout CrossingRecord, _ onEvent: (@Sendable (ReturnEvent) -> Void)?,
        _ body: (inout CrossingRecord) async throws -> Void
    ) async throws(CrossingError) {
        if Task.isCancelled { throw .cancelled }
        if !name.applies(to: r.traveller) {
            r.back!.done.append(name)
            return
        }
        onEvent?(.step(name))
        do {
            try await body(&r)
        } catch CrossingError.failed(_, let why), CrossingError.failedBack(_, let why) {
            // The file moves are shared with the crossing and name its steps: the screen shows this one.
            throw .failedBack(name, why)
        } catch let error as CrossingError {
            throw error
        } catch {
            throw .failedBack(name, error.localizedDescription)
        }
        r.back!.done.append(name)
        try? store.save(r)
        onEvent?(.stepDone(name))
    }

    func undoBack(_ record: CrossingRecord, _ onEvent: (@Sendable (ReturnEvent) -> Void)?) async -> [String] {
        var r = record
        guard r.phase == .returning, var back = r.back else { return [] }
        let a = r.traveller
        var problems: [String] = []
        var warnings: [String] = []
        let running = ReturnStep.allCases.first { !back.done.contains($0) }
        let partial = running.map { [.preflight, .bindSeat, .cleanUp].contains($0) ? [] : [$0] } ?? []
        let steps = Array((back.done + partial).reversed())
        if steps.contains(.moveConversation), let why = await undoBlocker(r) { return [why] }
        for name in steps {
            if name.applies(to: a) { onEvent?(.undoing(name)) }
            do {
                switch name {
                case .preflight, .cleanUp:
                    break
                case .stopOnMac:
                    let started: Result<String?, CrossingError>
                    do { started = .success(try await resumeOnMac(a, midway: running == .stopOnMac, asked: back.pauseAsked == true)) } catch {
                        started = .failure(error)
                    }
                    if let token = back.macSeatToken {
                        try await ops.bindSeatOnMac(a, token: token)
                        back.macSeatToken = nil
                    }
                    if let handle = try started.get() { r.macHandle = handle }
                case .commitWork:
                    guard name.applies(to: a) else { break }
                    if let code = back.code {
                        try await ops.undoCommitOnMac(a, code)
                    } else if let warning = try await ops.undoUnnotedCommitOnMac(a) {
                        warnings.append(warning)
                    }
                case .sendCode:
                    if let code = back.code, let was = back.windowsCheckout { try await ops.undoSendCode(a, code, was) }
                case .moveConversation, .moveKey, .moveCursor:
                    for file in r.backFiles.reversed() where name.kinds.contains(file.kind) && back.moved.contains(file.kind) {
                        _ = try await ops.moveToMac(file)
                        if file.kind == .conversation, let left = await ops.leaveResults(file, onWindows: true) { warnings.append(left) }
                        back.moved.removeAll { $0 == file.kind }
                        r.back = back
                        try? store.save(r)
                    }
                case .bindSeat:
                    guard a.seat != nil, !a.joinedOnMac else { break }
                    r.seatToken = try await ops.holdSeat(a)
                    try? store.save(r)
                case .startOnWindows:
                    try await ops.stopOnWindows(a)
                }
            } catch {
                problems.append(error.description)
            }
        }
        r.back = back
        if problems.isEmpty {
            r.phase = .arrived
            r.back = nil
        }
        try? store.save(r)
        updateSleep()
        return problems + warnings
    }

    private func resumeOnMac(_ a: CrossingAgent, midway: Bool, asked: Bool) async throws(CrossingError) -> String? {
        if midway {
            guard asked else { return nil }
            let deadline = clock.now() + Self.dyingTime
            var alive = await ops.aliveOnMac(a)
            while alive != false, clock.now() < deadline {
                await clock.sleep(Self.dyingPoll)
                alive = await ops.aliveOnMac(a)
            }
            if alive == true { return nil }
            if alive == nil { throw .failedBack(.stopOnMac, "não consegui ver se o \(a.handle) ainda roda no Mac") }
        }
        return try await ops.startOnMac(a, prompt: a.stayedPrompt)
    }

    func recoverReturn(_ record: CrossingRecord) async -> [String] {
        let log = CrossingLog.loggedReturn(record.agent.handle)
        BridgeLog.write(.info, .ponte, "\(record.agent.handle) · a volta ficou pela metade: terminando ou desfazendo")
        if record.back?.done.contains(.startOnWindows) == true {
            return await finishBack(record, log)
        }
        return await undoBack(record, log)
    }
}
