import Foundation
import Synchronization
import Testing

@testable import BridgeCore

@Suite struct CrossingSharedFolderTests {
    enum Write: String, CaseIterable, Sendable {
        case changed = "a.txt"
        case broughtByTheAgent = "b.txt"
        case new = "novo.txt"
        case ignored = "ignorado.log"
    }

    static let late = "escrito a meio da travessia"

    struct Moved {
        let world: NativeWorld
        let folder: String
        let result: Result<CrossingRecord, CrossingError>
        let said: [String]
        let dir: URL
        let engine: CrossingEngine

        var text: (Write) -> String { { [folder] in (try? String(contentsOfFile: "\(folder)/\($0.rawValue)", encoding: .utf8)) ?? "" } }
        func kept(_ file: Write) async throws -> String {
            try await NativeWorld.sh(
                folder, "for r in $(git for-each-ref --format='%(refname)' refs/kiwibridge/guardado); do git show $r:\(file.rawValue); done")
        }
        func clean() {
            try? FileManager.default.removeItem(atPath: world.root)
            try? FileManager.default.removeItem(at: dir)
        }
    }

    static func move(_ files: [Write], goesBack: Bool, undone: Bool, running script: String? = nil) async throws -> Moved {
        let world = try await NativeWorld()
        for repo in [world.windows.repo, world.agent.macFolder] {
            _ = try await NativeWorld.sh(repo, "echo '*.log' >> .git/info/exclude")
        }
        let (engine, dir) = try world.engine()
        if goesBack { _ = try await engine.cross(world.agent).get() }
        let writesOnMac = goesBack != undone
        let folder = writesOnMac ? world.agent.macFolder : world.windows.repo
        let meanwhile: @Sendable () async -> Void = {
            for file in files {
                let path = "\(folder)/\(file.rawValue)"
                let before = (try? String(contentsOfFile: path, encoding: .utf8)) ?? ""
                if !before.contains(late) { try? Data("\(before)\(late)\n".utf8).write(to: URL(filePath: path)) }
            }
            if let script { _ = try? await NativeWorld.sh(folder, script) }
        }
        if goesBack {
            world.windows.state.withLock { ($0.meanwhile, $0.failsResume) = (meanwhile, undone) }
        } else {
            world.mac.state.withLock { ($0.meanwhile, $0.failsResume) = (meanwhile, undone) }
        }
        let said = Mutex<[String]>([])
        let result: Result<CrossingRecord, CrossingError>
        if goesBack {
            result = await engine.sendBack(world.agent.sessionID) { event in
                switch event {
                case .back(_, let warnings): said.withLock { $0 = warnings }
                case .stayed(_, let problems): said.withLock { $0 = problems }
                default: break
                }
            }
        } else {
            result = await engine.cross(world.agent) { event in
                switch event {
                case .arrived(let record): said.withLock { $0 = record.warnings }
                case .returned(_, let problems): said.withLock { $0 = problems }
                default: break
                }
            }
        }
        return Moved(world: world, folder: folder, result: result, said: said.withLock { $0 }, dir: dir, engine: engine)
    }

    @Test(arguments: [false, true], Write.allCases)
    func whatIsWrittenInTheFolderBeingLeftStaysThere(goesBack: Bool, file: Write) async throws {
        let moved = try await Self.move([file], goesBack: goesBack, undone: false)
        defer { moved.clean() }
        #expect(moved.result.failureValue == nil)
        #expect(moved.text(file).contains(Self.late))
        let keepsAll = [.changed, .broughtByTheAgent].contains(file)
        #expect(moved.said == (keepsAll ? [ProjectFolder(place: goesBack ? "Mac" : "Windows") { _ in CommandResult(exitCode: 1) }.stayed("b1")] : []))
        #expect(moved.text(.changed).contains("three") == keepsAll)
        let log = try await NativeWorld.sh(moved.folder, "git log --format=%s")
        #expect(log == "feito\nbase", "não fica commit da Bridge na história: \(log)")
    }

    enum Meanwhile: String, CaseIterable, Sendable {
        case deletes = "rm a.txt"
        case renames = "mv a.txt outro.txt && git add -N outro.txt"
        case stages = "echo 'escrito a meio da travessia' >> a.txt && git add a.txt"
        case commits = "echo 'escrito a meio da travessia' >> a.txt && git commit -qam 'de outra pessoa'"
    }

    @Test(arguments: [false, true], Meanwhile.allCases)
    func whateverSomeoneDoesInTheFolderBeingLeftIsStillThere(goesBack: Bool, does: Meanwhile) async throws {
        let moved = try await Self.move([], goesBack: goesBack, undone: false, running: does.rawValue)
        defer { moved.clean() }
        #expect(moved.result.failureValue == nil && moved.said.count == 1, "\(moved.said)")
        switch does {
        case .deletes: #expect(!FileManager.default.fileExists(atPath: "\(moved.folder)/a.txt"))
        case .renames:
            #expect(!FileManager.default.fileExists(atPath: "\(moved.folder)/a.txt"))
            #expect(FileManager.default.fileExists(atPath: "\(moved.folder)/outro.txt"))
        case .stages: #expect(moved.text(.changed).contains(Self.late))
        case .commits:
            #expect(moved.text(.changed).contains(Self.late) && moved.said[0].contains("Entrou um commit"))
            #expect(try await NativeWorld.sh(moved.folder, "git log -1 --format=%s") == "de outra pessoa")
        }
    }

    @Test(arguments: [false, true], Meanwhile.allCases)
    func whateverSomeoneDoesIsKeptBeforeUndoing(goesBack: Bool, does: Meanwhile) async throws {
        let moved = try await Self.move([], goesBack: goesBack, undone: true, running: does.rawValue)
        defer { moved.clean() }
        #expect(moved.result.failureValue != nil && moved.said.count == 1, "\(moved.said)")
        let kept = try await NativeWorld.sh(
            moved.folder, "r=$(git for-each-ref --format='%(refname)' refs/kiwibridge/guardado); git ls-tree --name-only $r; git show $r:a.txt 2>&1 || true")
        let keepsTheName = ![.deletes, .renames].contains(does)
        #expect(kept.contains(Self.late) == keepsTheName && kept.contains("b.txt"), "\(kept)")
        #expect(kept.hasPrefix("a.txt") == keepsTheName && kept.contains("outro.txt") == (does == .renames), "\(kept)")
    }

    @Test(arguments: [false, true]) func theNextMoveWaitsForTheFolderAndThenWorks(startsOnMac: Bool) async throws {
        let moved = try await Self.move([.changed], goesBack: startsOnMac, undone: false)
        defer { moved.clean() }
        moved.world.mac.state.withLock { $0.meanwhile = nil }
        moved.world.windows.state.withLock { $0.meanwhile = nil }
        func again() async -> Result<CrossingRecord, CrossingError> {
            startsOnMac ? await moved.engine.cross(moved.world.agent) : await moved.engine.sendBack(moved.world.agent.sessionID)
        }
        let refused = await again().failureValue
        #expect("\(refused.map(\.description) ?? "")".contains("mudanças sem commit"))
        #expect(moved.text(.changed).contains(Self.late))
        _ = try await NativeWorld.sh(moved.folder, "git stash push -q -u")
        #expect(await again().failureValue == nil)
        #expect(moved.text(.changed) == "one\ntwo\nthree\n")
        #expect(try await NativeWorld.sh(moved.folder, "git stash show -p").contains(Self.late))
    }

    @Test func windowsLineEndingsAreNotAChange() async throws {
        for touches in [false, true] {
            let world = try await NativeWorld()
            defer { try? FileManager.default.removeItem(atPath: world.root) }
            let repo = world.windows.repo
            _ = try await NativeWorld.sh(
                repo,
                """
                git config core.autocrlf true && git stash push -q -u && rm a.txt && git checkout -q a.txt && git stash pop -q
                printf 'one\\r\\ntwo\\r\\nfour\\r\\n' > a.txt && git add -A && git commit -qm wip
                """)
            if touches { _ = try await NativeWorld.sh(repo, "touch -t 202001010000 a.txt b.txt") }
            let left = await ProjectFolder(place: "Windows") { await world.windows.realGit($0) }.leave("HEAD~1")
            #expect(left == .asBefore)
            #expect(try await NativeWorld.sh(repo, "git status --porcelain").isEmpty)
            #expect(FileManager.default.contents(atPath: "\(repo)/a.txt") == Data("one\r\ntwo\r\n".utf8))
        }
    }

    @Test(arguments: [false, true]) func aFolderNobodyTouchedIsLeftAsItWas(goesBack: Bool) async throws {
        let moved = try await Self.move([], goesBack: goesBack, undone: false)
        defer { moved.clean() }
        #expect(moved.said.isEmpty)
        #expect(try await NativeWorld.sh(moved.folder, "git status --porcelain").isEmpty)
    }

    @Test func aFileWithOnlyItsDateChangedIsNotAChange() async throws {
        let world = try await NativeWorld()
        defer { try? FileManager.default.removeItem(atPath: world.root) }
        let repo = world.windows.repo
        _ = try await NativeWorld.sh(repo, "git commit -qam wip && touch -t 202001010000 a.txt")
        let left = await ProjectFolder(place: "Windows") { await world.windows.realGit($0) }.leave("HEAD~1")
        #expect(left == .asBefore)
    }

    @Test(arguments: [false, true], Write.allCases)
    func undoingKeepsWhatWasWrittenInTheFolderItArrivedAt(goesBack: Bool, file: Write) async throws {
        let moved = try await Self.move([file], goesBack: goesBack, undone: true)
        defer { moved.clean() }
        #expect(moved.result.failureValue != nil)
        if file == .ignored {
            #expect(moved.text(file).contains(Self.late))
            #expect(moved.said.isEmpty, "\(moved.said)")
        } else {
            #expect(try await moved.kept(file).contains(Self.late))
            #expect(moved.said.count == 1 && moved.said[0].contains("git show"), "\(moved.said)")
        }
        #expect(try await NativeWorld.sh(moved.folder, "git status --porcelain").isEmpty)
    }

    @Test(arguments: [false, true], ["echo tarde >> a.txt", "echo tarde > b.txt", "echo tarde > c.txt && git add c.txt"])
    func whatIsWrittenBeforeTheCodeArrivesStaysInTheFolder(goesBack: Bool, does: String) async throws {
        let world = try await NativeWorld()
        defer { try? FileManager.default.removeItem(atPath: world.root) }
        let (engine, dir) = try world.engine()
        defer { try? FileManager.default.removeItem(at: dir) }
        if goesBack { _ = try await engine.cross(world.agent).get() }
        let folder = goesBack ? world.windows.repo : world.agent.macFolder
        let meanwhile: @Sendable () async -> Void = { _ = try? await NativeWorld.sh(folder, does) }
        if goesBack { world.mac.state.withLock { $0.onStop = meanwhile } } else { world.windows.state.withLock { $0.onStop = meanwhile } }
        let error = goesBack ? await engine.sendBack(world.agent.sessionID).failureValue : await engine.cross(world.agent).failureValue
        #expect("\(error.map(\.description) ?? "")".contains("ganhou mudanças sem commit"))
        #expect(try await NativeWorld.sh(folder, "git status --porcelain | wc -l").contains("1"))
        #expect(try await NativeWorld.sh(folder, "cat a.txt b.txt c.txt 2>/dev/null || true").contains("tarde"))
        #expect(try await NativeWorld.sh(folder, "git for-each-ref refs/kiwibridge/guardado refs/kiwibridge/chegada").isEmpty)
        #expect(world.mac.state.withLock { $0.alive } == goesBack && world.windows.isAwake == !goesBack)
    }

    @Test func aCommitMadeOnTheMacBeforeTheCodeArrivesIsNotLost() async throws {
        let world = try await NativeWorld()
        defer { try? FileManager.default.removeItem(atPath: world.root) }
        let (engine, dir) = try world.engine()
        defer { try? FileManager.default.removeItem(at: dir) }
        let folder = world.agent.macFolder
        world.windows.state.withLock {
            $0.onStop = { _ = try? await NativeWorld.sh(folder, "git checkout -q -b t12-fix && echo tarde > c.txt && git add . && git commit -qm tarde") }
        }
        #expect(await engine.cross(world.agent).failureValue != nil)
        #expect(try await NativeWorld.sh(folder, "git log -1 --format=%s t12-fix") == "tarde")
        #expect(world.windows.isAwake)
    }

    @Test(arguments: [nil, "guardado em x"]) func theErrorNeverLosesWhereItWasKept(kept: String?) async {
        let said = await ProjectFolder.saying { () async throws(CrossingError) in kept }
        #expect(said == (kept.map { ". \($0)" } ?? ""))
        let failed = await ProjectFolder.saying { () async throws(CrossingError) -> String? in
            throw .failed(.bringCode, ProjectFolder.joined("não deu", kept))
        }
        #expect(failed.contains("não deu") && kept.map { failed.contains($0) } != false)
    }

    @Test(arguments: [false, true]) func undoingAFolderNobodyTouchedKeepsNothingAside(goesBack: Bool) async throws {
        let moved = try await Self.move([], goesBack: goesBack, undone: true)
        defer { moved.clean() }
        #expect(moved.result.failureValue != nil && moved.said.isEmpty, "\(moved.said)")
        #expect(try await NativeWorld.sh(moved.folder, "git for-each-ref refs/kiwibridge/guardado").isEmpty)
    }
}
