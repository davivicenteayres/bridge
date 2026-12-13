import Foundation

// The way back, Mac → Windows (T1041). See CrossingReturn.swift for what moves and why.

extension CrossingEngine {
    /// Sends an agent that came from the Windows back there. Cancelling the calling task stops at the
    /// next step and undoes what was done: the agent then runs on the Mac again.
    public func sendBack(_ sessionID: String, onEvent: (@Sendable (ReturnEvent) -> Void)? = nil) async -> Result<CrossingRecord, CrossingError> {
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
        let a = r.agent

        // Nothing is touched (and the journal stays `arrived`) until the checks pass.
        onEvent?(.step(.preflight))
        guard r.phase == .arrived else {
            throw .refused(
                r.phase == .crossing
                    ? "Esse agente ainda está atravessando pro Mac." : "Uma volta desse agente ficou no meio: abra a Bridge de novo pra ela ser desfeita.",
                twin: false)
        }
        if let problem = a.problem { throw .refused(problem, twin: false) }
        let list: StayHereList
        do { list = try stayHere() } catch let error as StayHereStore.LoadError {
            throw .refused(error.description, twin: false)
        } catch {
            throw .refused(StayHereStore.LoadError(why: error.localizedDescription).description, twin: false)
        }
        if let why = list.refusal(handle: a.handle, macFolder: a.macFolder) { throw .refused(why, twin: false) }
        if a.neverLeaves { throw .refused("O \(a.handle) está marcado \"nunca sai daqui\": ele fica neste Mac.", twin: false) }
        guard a.preset != nil else {
            throw .refused("Não sei com que preset o \(a.handle) rodava no Windows, então não consigo reabrir ele lá.", twin: false)
        }
        guard let token = r.seatToken else {
            throw .refused("O diário da travessia não tem o token do assento do Windows: sem ele, o \(a.handle) não volta ao canal lá.", twin: false)
        }
        let versions = try await ops.kiwiVersions()
        if let why = Self.versionProblem(windows: versions.windows, mac: versions.mac) { throw .refused(why, twin: false) }
        try await ops.returnPreflight(r)

        r.phase = .returning
        r.back = WayBack(startedAt: now())
        r.back!.done.append(.preflight)
        do { try store.save(r) } catch {
            r.phase = .arrived
            r.back = nil
            throw .failedBack(.preflight, "não consegui guardar o diário da volta: \(error.localizedDescription)")
        }
        onEvent?(.stepDone(.preflight))

        try await backStep(.stopOnMac, &r, onEvent) { r in try await self.ops.pauseOnMac(r) }
        try await backStep(.commitWork, &r, onEvent) { r in r.back!.code = try await self.ops.commitOnMac(a) }
        try await backStep(.sendCode, &r, onEvent) { r in r.back!.windowsCheckout = try await self.ops.sendCode(a, r.back!.code!) }
        for name in [ReturnStep.moveConversation, .moveKey, .moveCursor] {
            try await backStep(name, &r, onEvent) { r in
                for file in r.files where name.kinds.contains(file.kind) {
                    if try await self.ops.moveToWindows(file) { r.back!.moved.append(file.kind) }
                    try? self.store.save(r)
                }
            }
        }
        try await backStep(.bindSeat, &r, onEvent) { _ in try await self.ops.giveSeatBack(a, token: token) }
        try await backStep(.startOnWindows, &r, onEvent) { _ in try await self.ops.startOnWindows(a) }

        // It runs on the Windows. From here on nothing is undone.
        return await finishBack(r, onEvent)
    }

    /// The Mac and the Windows' leftovers, then the journal (and the token) goes.
    private func finishBack(_ r: CrossingRecord, _ onEvent: (@Sendable (ReturnEvent) -> Void)?) async -> [String] {
        onEvent?(.step(.cleanUp))
        let warnings = await ops.finishReturn(r.agent, r.back?.code ?? CodeSnapshot(branch: "", base: ""))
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

    /// Undoes the way back, last first: the agent runs on the Mac again and the journal is `arrived`.
    /// Keeps going past an undo that fails; then the journal stays `returning` for a person.
    func undoBack(_ record: CrossingRecord, _ onEvent: (@Sendable (ReturnEvent) -> Void)?) async -> [String] {
        var r = record
        guard r.phase == .returning, var back = r.back else { return [] }
        let a = r.agent
        var problems: [String] = []
        // A step that failed midway is undone too, from what the journal says, except two: a stop that
        // failed (the agent may still run on the Mac: opening it again would make two) and a seat bind
        // that failed (kiwi binds or doesn't; holding again over a hold would fail).
        let running = ReturnStep.allCases.first { !back.done.contains($0) }
        let partial = running.map { [.preflight, .stopOnMac, .bindSeat, .cleanUp].contains($0) ? [] : [$0] } ?? []
        for name in (back.done + partial).reversed() {
            onEvent?(.undoing(name))
            do {
                switch name {
                case .preflight, .cleanUp:
                    break
                case .stopOnMac:
                    r.macHandle = try await ops.startOnMac(a, prompt: a.stayedPrompt)
                case .commitWork:
                    if let code = back.code { try await ops.undoCommitOnMac(a, code) }
                case .sendCode:
                    if let code = back.code, let was = back.windowsCheckout { try await ops.undoSendCode(a, code, was) }
                case .moveConversation, .moveKey, .moveCursor:
                    for file in r.files.reversed() where name.kinds.contains(file.kind) && back.moved.contains(file.kind) {
                        _ = try await ops.moveToMac(file)
                        back.moved.removeAll { $0 == file.kind }
                        r.back = back
                        try? store.save(r)
                    }
                case .bindSeat:
                    // Held again: a new token, kept for the next try.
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
        return problems
    }

    /// A way back the app left halfway: finished if the agent already runs on the Windows, else undone.
    func recoverReturn(_ record: CrossingRecord) async -> [String] {
        if record.back?.done.contains(.startOnWindows) == true {
            return await finishBack(record, nil)
        }
        return await undoBack(record, nil)
    }
}
