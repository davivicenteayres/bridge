import Foundation

public enum SessionEnd {
    public struct Outcome: Sendable, Equatable {
        public enum State: Sendable, Equatable {
            case removed
            case stoppedButListed(String)
            case failed(SessionError)
        }

        public var state: State
        public var freedSeat: String?
        public var seatProblem: String?

        public init(_ state: State, freedSeat: String? = nil, seatProblem: String? = nil) {
            self.state = state
            self.freedSeat = freedSeat
            self.seatProblem = seatProblem
        }

        public static let removed = Outcome(.removed)
        public static func failed(_ error: SessionError) -> Outcome { Outcome(.failed(error)) }
    }

    public struct Confirmation: Sendable, Equatable {
        public var title: String
        public var action: String
        public var message: String
    }

    public static func canEnd(_ session: BackgroundSession) -> Bool {
        session.kind == .background && session.attachID != nil
    }

    public static func action(for session: BackgroundSession) -> String {
        session.isAlive ? "Parar" : "Tirar da lista"
    }

    public static func confirmation(_ session: BackgroundSession, on device: SessionDevice, seat: ChannelSeat? = nil) -> Confirmation {
        var lines: [String] = []
        if session.isAlive {
            lines.append("O agente para no \(device.label) e sai da lista.")
        } else {
            lines.append("O agente não está mais rodando no \(device.label). Ele sai da lista.")
        }
        lines.append("A conversa fica guardada: dá pra voltar a ela com claude --resume.")
        lines.append("Se ele abriu um worktree e não há nada sem push, o worktree sai junto.")
        if let seat {
            lines.append("O assento de @\(seat.handle) no canal \(seat.channel) fica livre, e o canal não acorda o agente.")
        }
        let verb = action(for: session)
        return Confirmation(title: "\(verb) o agente \(session.label)?", action: verb, message: lines.joined(separator: " "))
    }

    public static func releaseCommand(_ seat: ParkedSeat, on device: SessionDevice) -> String {
        let kiwi =
            switch device {
            case .mac: "kiwi"
            case .windows: #"& "$env:USERPROFILE\.kiwi\bin\kiwi.exe""#
            }
        return "\(kiwi) -c \(seat.channel) --as \(seat.handle) seat release --stale --force"
    }

    static func stuckSeat(_ seat: ParkedSeat, on device: SessionDevice, why: SessionError) -> String {
        let place = device == .windows ? "no PowerShell do Windows" : "no terminal do Mac"
        return "O assento de @\(seat.handle) ficou segurado, sem agente (\(why.description)). Pra soltar, rode \(place): "
            + releaseCommand(seat, on: device)
    }

    public static func notice(_ outcome: Outcome, session: BackgroundSession, on device: SessionDevice) -> String {
        var text =
            switch outcome.state {
            case .removed: "O agente \(session.label) saiu da lista do \(device.label)."
            case .stoppedButListed(let why): "O agente \(session.label) parou, mas continua na lista: \(why)"
            case .failed(let error): "Não parei o agente \(session.label): \(error.description)"
            }
        if let handle = outcome.freedSeat { text += " O assento de @\(handle) ficou livre." }
        if let problem = outcome.seatProblem { text += " \(problem)" }
        return text
    }
}

extension ChannelSeats {
    public func seat(of session: BackgroundSession) -> ChannelSeat? {
        if let pid = session.pid, let seat = seats.first(where: { $0.running && $0.pid == pid }) { return seat }
        guard let sessionID = session.sessionID, !sessionID.isEmpty else { return nil }
        return seats.first { $0.session == sessionID }
    }
}

extension BackgroundSessions {
    public func remove(_ id: String) async -> SessionError? {
        guard Self.isValidShortID(id) else { return .invalid("Agente inválido: \(id)") }
        return Self.error(await claude(["rm", id], in: nil, timeout: config.stopTimeout), doing: "Tirar o agente da lista")
    }

    public func releaseSeat(_ seat: ParkedSeat, in folder: String) async -> SessionError? {
        guard let token = seat.token, CrossingAgent.isToken(token) else { return .invalid("Assento de @\(seat.handle) sem token.") }
        if let problem = Self.seatProblem(seat) ?? folderProblem(folder) { return .invalid(problem) }
        let arguments = ["-c", seat.channel, "--as", seat.handle, "seat", "release"]
        return Self.error(
            await run(.kiwi, arguments, in: folder, seatToken: token, timeout: config.stopTimeout), doing: "Soltar o assento de @\(seat.handle)",
            folder: folder)
    }

    public func end(_ session: BackgroundSession) async -> SessionEnd.Outcome {
        guard SessionEnd.canEnd(session), let id = session.attachID else {
            return .failed(.invalid("Esse agente não tem um id que a Bridge reconheça."))
        }
        let held: ParkedSeat?
        switch await holdSeat(of: session) {
        case .success(let seat): held = seat
        case .failure(let error): return .failed(error)
        }
        if session.isAlive, let error = await stop(id) {
            await giveBack(held, to: session)
            return .failed(error)
        }
        var outcome = SessionEnd.Outcome.removed
        if let error = await remove(id) {
            guard session.isAlive else {
                await giveBack(held, to: session)
                return .failed(error)
            }
            outcome.state = .stoppedButListed(error.description)
        }
        if let held {
            if let error = await releaseSeat(held, in: session.cwd) {
                outcome.seatProblem = SessionEnd.stuckSeat(held, on: device, why: error)
            } else {
                outcome.freedSeat = held.handle
            }
        }
        return outcome
    }

    func holdSeat(of session: BackgroundSession) async -> Result<ParkedSeat?, SessionError> {
        let seat: ChannelSeat?
        switch await seats() {
        case .success(let all): seat = ChannelSeats(seats: all).seat(of: session)
        case .failure(.claudeMissing): seat = nil
        case .failure(let error):
            return .failure(.failed("Não li os assentos do canal (\(error.description)). O agente não parou, pra o canal não acordá-lo depois."))
        }
        guard let seat else { return .success(nil) }
        var parked = ParkedSeat(channel: seat.channel, handle: seat.handle)
        switch await holdSeat(parked, in: session.cwd) {
        case .success(let token):
            parked.token = token
            return .success(parked)
        case .failure(let error):
            return .failure(.failed("Não consegui segurar o assento de @\(seat.handle) (\(error.description)). O agente não parou."))
        }
    }

    func giveBack(_ held: ParkedSeat?, to session: BackgroundSession) async {
        guard let held, let sessionID = session.sessionID else { return }
        _ = await bindSeat(held, sessionID: sessionID, in: session.cwd)
    }
}
