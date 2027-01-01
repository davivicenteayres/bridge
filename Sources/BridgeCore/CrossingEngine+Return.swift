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
        let a = r.agent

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
        var going = r
        going.back = WayBack(startedAt: now())
        try await ops.returnPreflight(going)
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
            r.back!.options = await self.ops.keptOptions(a, on: .mac)
            r.back!.pauseAsked = true
            try self.store.save(r)
            r.back!.mayWake = try await self.ops.pauseOnMac(r, takesOff: r.back!.options != nil)
        }
        try await backStep(.commitWork, &r, onEvent) { r in r.back!.code = try await self.ops.commitOnMac(a) }
        try await backStep(.sendCode, &r, onEvent) { r in r.back!.windowsCheckout = try await self.ops.sendCode(a, r.back!.code!) }
        try await backStep(.moveConversation, &r, onEvent) { r in
            for file in r.files where file.kind == .conversation {
                if try await self.ops.sendToWindows(file) { r.back!.moved.append(file.kind) }
                try? self.store.save(r)
            }
        }
        try await backStep(.startOnWindows, &r, onEvent) { r in
            try await self.ops.startOnWindows(a)
            try await self.staysAsleepHere(r, .startOnWindows)
        }

        return await finishBack(r, onEvent)
    }

    private func quietsWindows(_ r: CrossingRecord) async throws(CrossingError) {
        guard r.mayWake == true else { return }
        switch await ops.aliveOnWindows(r.agent) {
        case false?: return
        case true?: try await ops.stopOnWindows(r.agent)
        case nil: throw .failedBack(.startOnWindows, "não consegui ver se ele continua parado no Windows")
        }
    }

    private func staysAsleepHere(_ r: CrossingRecord, _ name: ReturnStep) async throws(CrossingError) {
        guard r.back?.mayWake == true, name != .stopOnMac else { return }
        switch await ops.aliveOnMac(r.agent) {
        case false?: return
        case true?: throw .failedBack(name, Self.woken(on: .mac))
        case nil: throw .failedBack(name, "não consegui ver se ele continua parado no Mac")
        }
    }

    private func finishBack(_ r: CrossingRecord, _ onEvent: (@Sendable (ReturnEvent) -> Void)?) async -> [String] {
        onEvent?(.step(.cleanUp))
        let warnings = await ops.finishReturn(r.agent, r.back?.code ?? CodeSnapshot(branch: "", base: ""))
        await giveOldSeatBack(r)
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
        if !name.applies(to: r.agent) {
            r.back!.done.append(name)
            return
        }
        onEvent?(.step(name))
        do {
            try await quietsWindows(r)
            try await staysAsleepHere(r, name)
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
        let a = r.agent
        var problems: [String] = []
        var warnings: [String] = []
        let running = ReturnStep.allCases.first { !back.done.contains($0) }
        let partial = running.map { [.preflight, .cleanUp].contains($0) ? [] : [$0] } ?? []
        let steps = Array((back.done + partial).reversed())
        if steps.contains(.moveConversation), let why = await undoBlocker(r) { return [why] }
        do { try await quietsWindows(r) } catch {
            return [error.description, Self.notWoken(a, on: .mac, whileOn: .windows)]
        }
        for name in steps {
            if name.applies(to: a) { onEvent?(.undoing(name)) }
            do {
                switch name {
                case .preflight, .cleanUp:
                    break
                case .stopOnMac:
                    if let handle = try await resumeOnMac(a, back, midway: running == .stopOnMac) { r.macHandle = handle }
                case .commitWork:
                    guard name.applies(to: a) else { break }
                    if let code = back.code {
                        try await ops.undoCommitOnMac(a, code)
                    } else if let warning = try await ops.undoUnnotedCommitOnMac(a) {
                        warnings.append(warning)
                    }
                case .sendCode:
                    if let code = back.code, let was = back.windowsCheckout, let kept = try await ops.undoSendCode(a, code, was) { warnings.append(kept) }
                case .moveConversation:
                    for file in r.files where file.kind == .conversation && back.moved.contains(file.kind) {
                        _ = try await ops.moveToMac(file)
                        if let left = await ops.leaveResults(file, onWindows: true) { warnings.append(left) }
                        back.moved.removeAll { $0 == file.kind }
                        r.back = back
                        try? store.save(r)
                    }
                case .startOnWindows:
                    try await ops.stopOnWindows(a)
                }
            } catch {
                problems.append(error.description)
                if name == .startOnWindows {
                    problems.append(Self.notWoken(a, on: .mac, whileOn: .windows))
                    break
                }
            }
        }
        r.back = back
        if problems.isEmpty {
            await giveOldMacSeatBack(r)
            r.phase = .arrived
            r.back = nil
        }
        try? store.save(r)
        updateSleep()
        return problems + warnings
    }

    private func resumeOnMac(_ a: CrossingAgent, _ back: WayBack, midway: Bool) async throws(CrossingError) -> String? {
        if midway {
            guard back.pauseAsked == true else { return nil }
            switch await dies({ await self.ops.aliveOnMac(a) }) {
            case true?: break
            case false?: return nil
            case nil: throw .failedBack(.stopOnMac, "não consegui ver se o \(a.handle) ainda roda no Mac")
            }
        }
        if back.mayWake == true, await ops.aliveOnMac(a) == true { return nil }
        return try await ops.startOnMac(a, prompt: a.stayedPrompt, options: back.options)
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
