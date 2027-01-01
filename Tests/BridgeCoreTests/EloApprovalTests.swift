import Foundation
import Security
import Synchronization
import Testing
@testable import BridgeCore

@Suite struct EloSignedTextTests {
    static let session = "5af853de-38d0-483b-94c0-0f58eb87dc79"
    static let nonce = "q83vEjRWeJCrze8SNFZ4kKvN7xI0VniQq83vEjRWeJA"

    static func text(_ command: Elo.Command, _ checked: Elo.Checked = Elo.Checked(summary: [])) -> String {
        EloApproval.text(body: EloApproval.body(command, checked: checked) ?? "", nonce: nonce)
    }

    @Test func aLineBreakOrOtherControlInANameOrValueMakesNoText() {
        let stop = Elo.Command.sessionStop(session: Self.session)
        #expect(EloApproval.body(stop, checked: Elo.Checked(summary: [], signed: [Elo.Line("commit", "a\nb")])) == nil)
        #expect(EloApproval.body(stop, checked: Elo.Checked(summary: [], signed: [Elo.Line("commit", "a\u{0}b")])) == nil)
        #expect(EloApproval.body(stop, checked: Elo.Checked(summary: [], signed: [Elo.Line("re\npo", "x")])) == nil)
        #expect(EloApproval.body(stop, checked: Elo.Checked(summary: [], signed: [Elo.Line("repo", "dev/side-project")])) != nil)
    }

    @Test func aStopIsTheActionTheSessionAndTheNonce() {
        #expect(
            Self.text(.sessionStop(session: Self.session))
                == "kiwibridge-elo-action-v1\naction:session.stop\nsession:\(Self.session)\nnonce:\(Self.nonce)\n")
    }

    @Test func parkAndResumeHaveNoArgLines() {
        #expect(Self.text(.macPark(now: nil)) == "kiwibridge-elo-action-v1\naction:mac.park\nnonce:\(Self.nonce)\n")
        #expect(Self.text(.macResume) == "kiwibridge-elo-action-v1\naction:mac.resume\nnonce:\(Self.nonce)\n")
    }

    @Test func parkSignsNowOnlyWhenTheWindowsSendsIt() throws {
        #expect(Self.text(.macPark(now: false)) == "kiwibridge-elo-action-v1\naction:mac.park\nnow:false\nnonce:\(Self.nonce)\n")
        let shared = try String(contentsOf: Self.sharedParkNow, encoding: .utf8)
        #expect(Self.text(.macPark(now: true)) == shared)
    }

    static let sharedParkNow = URL(filePath: #filePath)
        .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
        .appending(path: "tauri/core/src/elo/signed-park-now.txt")

    static let message = "Oi! 👋 Confere o teste\ne me diz: \"passou\"?"

    static let sharedStart = URL(filePath: #filePath)
        .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
        .appending(path: "tauri/core/src/elo/signed-start.txt")

    @Test func aStartSignsTheSameTextAsTheWindowsFromTheSharedVector() throws {
        let start = Elo.Start(preset: "builder", project: "work/side-project", name: "b1-side-project", message: Self.message)
        let shared = try String(contentsOf: Self.sharedStart, encoding: .utf8)
        #expect(Self.text(.sessionStart(start)) == shared)
        #expect(!shared.contains("/Users"))
    }

    @Test func aMessageSignsItsAgentAndItsHashLikeTheWindows() throws {
        let shared = try String(
            contentsOf: Self.sharedStart.deletingLastPathComponent().appending(path: "signed-message.txt"), encoding: .utf8)
        #expect(Self.text(.sessionMessage(Elo.Said(session: Self.session, message: Self.message))) == shared)
    }

    @Test func aStartWithoutAMessageSignsThatThereIsNoneLikeTheWindows() throws {
        let start = Elo.Start(preset: "builder", project: "work/side-project", name: "b1-side-project")
        let shared = try String(
            contentsOf: Self.sharedStart.deletingLastPathComponent().appending(path: "signed-start-no-message.txt"), encoding: .utf8)
        #expect(Self.text(.sessionStart(start)) == shared)
        #expect(shared.contains("\nmessage:none\n"))
    }

    @Test func aStartInTheStandardFolderSignsTheSameTextAsTheWindows() throws {
        let shared = try String(
            contentsOf: Self.sharedStart.deletingLastPathComponent().appending(path: "signed-start-default-folder.txt"), encoding: .utf8)
        let checked = Elo.Checked(summary: [], signed: [Elo.Line("mac.name", "b-1"), EloSessionRules.trust], folder: "/Users/dev/Bridge")
        let body = try #require(EloApproval.body(.sessionStart(Elo.Start(preset: "builder")), checked: checked))
        let nonce = try #require(shared.split(separator: "\n").last?.dropFirst("nonce:".count))
        #expect(EloApproval.text(body: body, nonce: String(nonce)) == shared)
    }

    @Test func aStartSortsItsArgsByTheBytesOfTheNameAndSignsOnlyTheHashOfTheMessage() {
        let start = Elo.Start(preset: "builder", project: "work/side-project", name: "b1-side-project", message: Self.message)
        #expect(
            Self.text(.sessionStart(start))
                == """
                kiwibridge-elo-action-v1
                action:session.start
                message.sha256:\(EloApproval.sha256Hex(Self.message))
                name:b1-side-project
                preset:builder
                project:work/side-project
                nonce:\(Self.nonce)

                """)
        var unnamed = start
        unnamed.name = nil
        #expect(!Self.text(.sessionStart(unnamed)).contains("name:"))
        #expect(!Self.text(.sessionStart(start)).contains("eyJyb29tIjoieCJ9"))
        #expect(EloApproval.sha256Hex("abc") == "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
    }

    @Test func theMacLinesComeAfterTheArgs() {
        let checked = Elo.Checked(
            summary: ["side-project"],
            signed: [
                Elo.Line("repo", "dev/side-project"), Elo.Line("commit", String(repeating: "a", count: 40)), Elo.Line("command", "swift-test"),
            ])
        #expect(
            Self.text(.sessionStop(session: "5af853de-0000-4000-8000-000000000001"), checked)
                == "kiwibridge-elo-action-v1\naction:session.stop\nsession:5af853de-0000-4000-8000-000000000001\nrepo:dev/side-project\ncommit:\(String(repeating: "a", count: 40))\ncommand:swift-test\nnonce:\(Self.nonce)\n"
        )
    }

    @Test func aNonceIs32RandomBytesInBase64URLWithoutPadding() {
        let one = EloApproval.newNonce()
        #expect(one.wholeMatch(of: /[A-Za-z0-9_-]{43}/) != nil)
        #expect(one != EloApproval.newNonce())
        #expect(EloApproval.base64URL(Data([0xFB, 0xFF])) == "-_8")
    }
}

@Suite struct EloNoncesTests {
    let start = Date(timeIntervalSince1970: 1_797_000_000)

    @Test func aNonceIsSpentOnce() {
        var nonces = EloNonces()
        let nonce = nonces.issue(for: "body", at: start)
        let first = nonces.spend(nonce, for: "body", at: start.addingTimeInterval(1))
        let again = nonces.spend(nonce, for: "body", at: start.addingTimeInterval(2))
        #expect(first)
        #expect(!again)
    }

    @Test func aNonceForAnotherRequestIsRefusedAndBurned() {
        var nonces = EloNonces()
        let nonce = nonces.issue(for: "stop A", at: start)
        let other = nonces.spend(nonce, for: "stop B", at: start)
        let right = nonces.spend(nonce, for: "stop A", at: start)
        #expect(!other)
        #expect(!right)
    }

    @Test func theTextIsComparedByItsBytesNotItsUnicodeForm() {
        var nonces = EloNonces()
        let nonce = nonces.issue(for: "folder:/Users/dev/Caf\u{E9}\n", at: start)
        let decomposed = nonces.spend(nonce, for: "folder:/Users/dev/Cafe\u{301}\n", at: start)
        #expect(!decomposed)
    }

    @Test func aNonceLastsTwoMinutes() {
        var nonces = EloNonces()
        let fresh = nonces.issue(for: "body", at: start)
        let old = nonces.issue(for: "body", at: start)
        let atTwo = nonces.spend(fresh, for: "body", at: start.addingTimeInterval(120))
        let pastTwo = nonces.spend(old, for: "body", at: start.addingTimeInterval(121))
        #expect(atTwo)
        #expect(!pastTwo)
    }

    @Test func atMostEightStayOpenAndTheOldestGoes() {
        var nonces = EloNonces()
        let first = nonces.issue(for: "body", at: start)
        let rest = (0..<8).map { _ in nonces.issue(for: "body", at: start) }
        #expect(nonces.count == 8)
        let oldest = nonces.spend(first, for: "body", at: start)
        #expect(!oldest)
        var spent = 0
        for nonce in rest where nonces.spend(nonce, for: "body", at: start) { spent += 1 }
        #expect(spent == 8)
    }
}

@Suite struct EloRSATests {
    static let opensslSPKI =
        "MIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEAtQJf7nh6P+MgrzGzRvbxbd+wIsSB2rl215/WrFtV3xeAjezG5dYrksR7M3kwQTYwLssCH6abfqKMmY+MV5erz4NGaABQ0u61ys+HMcqQbzDU6rqrc6ApluZabUrMTWoKRd5mLYcd4BsvZvErGhjmOCGhn/6ZjTL55b8vRj5By2Ci/9ZQ5KbFk2yS9DnQ4IJfhaX3rP7Yup9czQcAYsYujLHjS+yZqRXwJirwvvvZzI4lMJryeHBvZT/K7A6aXuIShFX0s5bLyN4pBa6yIsEw6QQgZPoPFeMlXJol/5DZkrg8qpu875rzsOxhCOwl+GFqBp76QIEPlg6yZEpNkR0G2wIDAQAB"
    static let opensslSignature =
        "c6x1GqOFKuxDHkVE5t/wkAgVM5FSFWl4AHYQPJ3NxyY5CkfQph/YcUEF5KhxlbtYlq31FJUpDFCtf+3bF9Q3WTGD8WFQVGljYqxyF3qPZ+u4rM2sLs/wy7ENG4q9PaWKtitHHdsx/Ru10Ht9dlcMf7BUelRgcBDRLGvwrEWBCiPKqFUSs+gsRLBAF8P2WMH7QKoblQtHC69NRGOx9OlyeHfkbKkmW/r1/sPT/us9IpOXrc6T+7w+1RzZyvLEITw6JhyUFCFtorHo2MgJIRKqCkS8kKGhFu4Z2r9dgk6iafLgQv1gE+k4Q/TArALrhoT0ZAX0CbzE7xG3MfdCOsjNeA=="
    static let ecSPKI =
        "MIIBSzCCAQMGByqGSM49AgEwgfcCAQEwLAYHKoZIzj0BAQIhAP////8AAAABAAAAAAAAAAAAAAAA////////////////MFsEIP////8AAAABAAAAAAAAAAAAAAAA///////////////8BCBaxjXYqjqT57PrvVV2mIa8ZR0GsMxTsPY7zjw+J9JgSwMVAMSdNgiG5wSTamZ44ROdJreBn36QBEEEaxfR8uEsQkf4vOblY6RA8ncDfYEt6zOg9KE5RdiYwpZP40Li/hp/m47n60p8D54WK84zV2sxXs7LtkBoN79R9QIhAP////8AAAAA//////////+85vqtpxeehPO5ysL8YyVRAgEBA0IABDtUpS5Q0tfDVriU1Q+RXrDchLcw1AYYSe84MwapixVNghtPJpYw67XgCVfY5frKixsM8TRZIofjEM1TXAPBy44="
    static let rsa1024SPKI =
        "MIGfMA0GCSqGSIb3DQEBAQUAA4GNADCBiQKBgQC+NXZTvS2Lu5c36qN5ZZADQIh/ioTxrmPcQzIWd6+sBMEPAnVTybyTu9t0aIbgNY0F7K4KhmI0Nc+/R6Wc3cuCpGx2cjUbicY1bWHDKv/Lb5Tobf464ep/tDIoYvro/QbLnanelaibpIK77lleBoUtJBPGfE4vS9rzWnEmJBke2QIDAQAB"

    static func data(_ base64: String) throws -> Data { try #require(Data(base64Encoded: base64)) }

    @Test func aSignatureFromOpenSSLChecksOut() throws {
        let text = EloSignedTextTests.text(.sessionStop(session: EloSignedTextTests.session))
        let spki = try Self.data(Self.opensslSPKI)
        let signature = try Self.data(Self.opensslSignature)
        #expect(EloRSA.verify(text, signature: signature, spki: spki))
        #expect(!EloRSA.verify(text.replacingOccurrences(of: "stop", with: "start"), signature: signature, spki: spki))
        var flipped = signature
        flipped[10] ^= 0x01
        #expect(!EloRSA.verify(text, signature: flipped, spki: spki))
    }

    @Test func onlyAnRSAKeyFrom2048To4096BitsIsAccepted() throws {
        #expect(EloRSA.isUsable(spki: try Self.data(Self.opensslSPKI)))
        #expect(!EloRSA.isUsable(spki: try Self.data(Self.ecSPKI)))
        #expect(!EloRSA.isUsable(spki: try Self.data(Self.rsa1024SPKI)))
    }

    @Test func aBrokenOrPaddedKeyIsRefused() throws {
        let spki = try Self.data(Self.opensslSPKI)
        #expect(!EloRSA.isUsable(spki: spki + Data([0x00])))
        #expect(!EloRSA.isUsable(spki: spki.prefix(100)))
        #expect(!EloRSA.isUsable(spki: Data()))
        #expect(!EloRSA.isUsable(spki: Data("not a key".utf8)))
        #expect(EloRSA.pkcs1(fromSPKI: spki) == spki.suffix(270))
    }
}

@Suite struct EloKeyStoreTests {
    @Test func keysAreSavedOwnerOnlyAndCanBeRemoved() throws {
        let folder = FileManager.default.temporaryDirectory.appending(path: "elo-keys-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: folder) }
        let store = EloKeyStore(url: folder.appending(path: "elo-keys.json"))
        #expect(store.load().isEmpty)
        let key = EloKey(name: "windows-hello", publicKey: EloRSATests.opensslSPKI, addedAt: Date(timeIntervalSince1970: 1_797_000_000))
        try store.add(key)
        try store.add(EloKey(name: "other", publicKey: EloRSATests.opensslSPKI, addedAt: Date(timeIntervalSince1970: 1_797_000_000)))
        #expect(store.key(named: "windows-hello") == key)
        let mode = try FileManager.default.attributesOfItem(atPath: store.url.path)[.posixPermissions] as? Int
        #expect(mode == 0o600)
        try store.remove(named: "windows-hello")
        #expect(store.load().map(\.name) == ["other"])
    }
}

final class FakeCheck: Sendable {
    let known = Mutex<Set<String>>([EloSignedTextTests.session])

    func check(_ command: Elo.Command) -> Result<Elo.Checked, Elo.Failure> {
        switch command {
        case .sessionStop(let session):
            guard known.withLock({ $0.contains(session) }) else { return .failure(Elo.Failure(.notFound, "Não achei o agente.")) }
            return .success(Elo.Checked(summary: ["Parar o agente side-project-b1 no Mac"]))
        default:
            return .success(Elo.Checked(summary: ["Desligar tudo no Mac"]))
        }
    }
}

final class TestClock: Sendable {
    let time = Mutex(Date(timeIntervalSince1970: 1_797_000_000))
    func now() -> Date { time.withLock { $0 } }
    func advance(_ seconds: TimeInterval) { time.withLock { $0 = $0.addingTimeInterval(seconds) } }
}

struct TestHelloKey {
    let privateKey: SecKey
    let spki: Data

    static let spkiHeader: [UInt8] = [
        0x30, 0x82, 0x01, 0x22, 0x30, 0x0D, 0x06, 0x09, 0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 0x01, 0x01, 0x01, 0x05, 0x00, 0x03, 0x82, 0x01, 0x0F, 0x00,
    ]

    init() throws {
        let attributes: [CFString: NSObject] = [kSecAttrKeyType: kSecAttrKeyTypeRSA as NSString, kSecAttrKeySizeInBits: NSNumber(value: 2048)]
        var error: Unmanaged<CFError>?
        let key = try #require(SecKeyCreateRandomKey(attributes as CFDictionary, &error))
        let pkcs1 = try #require(SecKeyCopyPublicKey(key).flatMap { SecKeyCopyExternalRepresentation($0, &error) }) as Data
        privateKey = key
        spki = Data(Self.spkiHeader) + pkcs1
    }

    func sign(_ text: String) throws -> String {
        var error: Unmanaged<CFError>?
        let signature = try #require(
            SecKeyCreateSignature(privateKey, .rsaSignatureMessagePKCS1v15SHA256, Data(text.utf8) as CFData, &error))
        return (signature as Data).base64EncodedString()
    }
}

@Suite struct EloApprovalConversationTests {
    static let session = EloSignedTextTests.session
    static let stopArgs = #"{"session":"\#(session)"}"#

    struct Challenged: Decodable {
        struct Result: Decodable {
            var nonce: String
            var summary: [String]
        }
        var result: Result?
    }

    let folder = FileManager.default.temporaryDirectory.appending(path: "elo-approval-\(UUID().uuidString)")
    let fake = FakeCheck()
    let clock = TestClock()

    func talk(registering key: TestHelloKey?) async throws -> EloConversation {
        let store = EloKeyStore(url: folder.appending(path: "elo-keys.json"))
        if let key {
            try store.add(EloKey(name: "windows-hello", publicKey: key.spki.base64EncodedString(), addedAt: clock.now()))
        }
        let clock = clock
        let talk = EloConversation(mac: FakeEloMac(), keys: store, now: { clock.now() })
        _ = await talk.receive(EloConversationTests.hello)
        return talk
    }

    static func approved(_ action: String, _ args: String, key: String = "windows-hello", nonce: String, signature: String) throws -> Elo.Request {
        let line =
            #"{"elo":1,"type":"request","id":"r-2","action":"\#(action)","args":\#(args),"approval":{"key":"\#(key)","nonce":"\#(nonce)","signature":"\#(signature)"}}"#
        guard case .request(let request) = Elo.parse(line) else { throw CocoaError(.coderInvalidValue) }
        return request
    }

    func challenge(_ talk: EloConversation, _ command: Elo.Command = .sessionStop(session: session)) async -> String {
        let fake = fake
        return await talk.challenge("c-1", command) { fake.check($0) }
    }

    func nonce(_ talk: EloConversation, _ command: Elo.Command = .sessionStop(session: session)) async throws -> String {
        let line = await challenge(talk, command)
        return try #require(try JSONDecoder().decode(Challenged.self, from: Data(line.utf8)).result).nonce
    }

    func refusal(_ talk: EloConversation, _ request: Elo.Request) async -> Elo.Code? {
        let fake = fake
        return await talk.refusal(request) { fake.check($0) }?.code
    }

    func stopText(_ nonce: String, session: String = session) -> String {
        "kiwibridge-elo-action-v1\naction:session.stop\nsession:\(session)\nnonce:\(nonce)\n"
    }

    @Test func theChallengeGivesANonceAndWhatTheWindowsShowsBeforeTheHello() async throws {
        defer { try? FileManager.default.removeItem(at: folder) }
        let talk = try await talk(registering: try TestHelloKey())
        let line = await challenge(talk)
        let result = try #require(try JSONDecoder().decode(Challenged.self, from: Data(line.utf8)).result)
        #expect(result.nonce.wholeMatch(of: /[A-Za-z0-9_-]{43}/) != nil)
        #expect(result.summary == ["Parar o agente side-project-b1 no Mac"])
    }

    @Test func withoutARegisteredKeyThereIsNoChallenge() async throws {
        let talk = try await talk(registering: nil)
        #expect(try EloConversationTests.answer(await challenge(talk)).error?.code == "not_allowed")
    }

    @Test func theAreaRefusingTheArgsAnswersTheChallenge() async throws {
        defer { try? FileManager.default.removeItem(at: folder) }
        let talk = try await talk(registering: try TestHelloKey())
        let line = await challenge(talk, .sessionStop(session: "0f0f0f0f-1111-4222-8333-444455556666"))
        #expect(try EloConversationTests.answer(line).error?.code == "not_found")
    }

    @Test func untilAnAreaServesAChangeTheChallengeAndTheRequestSaySo() async throws {
        defer { try? FileManager.default.removeItem(at: folder) }
        let key = try TestHelloKey()
        let talk = try await talk(registering: key)
        let challenge = #"{"elo":1,"type":"request","id":"c-1","action":"elo.challenge","args":{"action":"mac.park","args":{}}}"#
        #expect(try EloConversationTests.answer(await talk.receive(challenge).lines.first).error?.code == "unknown_action")
        let nonce = EloApproval.newNonce()
        let line =
            #"{"elo":1,"type":"request","id":"r-2","action":"mac.park","args":{},"approval":{"key":"windows-hello","nonce":"\#(nonce)","signature":"c2ln"}}"#
        #expect(try EloConversationTests.answer(await talk.receive(line).lines.first).error?.code == "unknown_action")
    }

    @Test func aSignedRequestPassesOnce() async throws {
        defer { try? FileManager.default.removeItem(at: folder) }
        let key = try TestHelloKey()
        let talk = try await talk(registering: key)
        let nonce = try await nonce(talk)
        let request = try Self.approved("session.stop", Self.stopArgs, nonce: nonce, signature: try key.sign(stopText(nonce)))
        #expect(await refusal(talk, request) == nil)
        #expect(await refusal(talk, request) == .notAllowed)
    }

    @Test func parkHasNoArgsAndIsSignedTheSameWay() async throws {
        defer { try? FileManager.default.removeItem(at: folder) }
        let key = try TestHelloKey()
        let talk = try await talk(registering: key)
        let nonce = try await nonce(talk, .macPark(now: nil))
        let text = "kiwibridge-elo-action-v1\naction:mac.park\nnonce:\(nonce)\n"
        #expect(await refusal(talk, try Self.approved("mac.park", "{}", nonce: nonce, signature: try key.sign(text))) == nil)
    }

    @Test func aSignatureOverOtherArgsOrByAnotherKeyPassesNothing() async throws {
        defer { try? FileManager.default.removeItem(at: folder) }
        let key = try TestHelloKey()
        let talk = try await talk(registering: key)
        let other = "0f0f0f0f-1111-4222-8333-444455556666"
        fake.known.withLock { _ = $0.insert(other) }
        let first = try await nonce(talk)
        let swapped = try Self.approved(
            "session.stop", #"{"session":"\#(other)"}"#, nonce: first, signature: try key.sign(stopText(first, session: other)))
        #expect(await refusal(talk, swapped) == .notAllowed)
        let second = try await nonce(talk)
        let stranger = try Self.approved("session.stop", Self.stopArgs, nonce: second, signature: try TestHelloKey().sign(stopText(second)))
        #expect(await refusal(talk, stranger) == .notAllowed)
        let third = try await nonce(talk)
        let unknownKey = try Self.approved("session.stop", Self.stopArgs, key: "other", nonce: third, signature: try key.sign(stopText(third)))
        #expect(await refusal(talk, unknownKey) == .notAllowed)
    }

    @Test func aNonceOlderThanTwoMinutesPassesNothing() async throws {
        defer { try? FileManager.default.removeItem(at: folder) }
        let key = try TestHelloKey()
        let talk = try await talk(registering: key)
        let nonce = try await nonce(talk)
        clock.advance(121)
        let request = try Self.approved("session.stop", Self.stopArgs, nonce: nonce, signature: try key.sign(stopText(nonce)))
        #expect(await refusal(talk, request) == .notAllowed)
    }

    @Test func aControlCharacterFromTheAreaIsBadArgsInTheChallengeAndTheRequest() async throws {
        defer { try? FileManager.default.removeItem(at: folder) }
        let key = try TestHelloKey()
        let talk = try await talk(registering: key)
        let dirty: EloConversation.Check = { _ in .success(Elo.Checked(summary: [], signed: [Elo.Line("commit", "a\nb")])) }
        let line = await talk.challenge("c-1", .sessionStop(session: Self.session), checking: dirty)
        #expect(try EloConversationTests.answer(line).error?.code == "bad_args")
        let nonce = try await nonce(talk)
        let request = try Self.approved("session.stop", Self.stopArgs, nonce: nonce, signature: try key.sign(stopText(nonce)))
        #expect(await talk.refusal(request, checking: dirty)?.code == .badArgs)
    }

    @Test func theAreaChecksAgainBeforeTheGateOpens() async throws {
        defer { try? FileManager.default.removeItem(at: folder) }
        let key = try TestHelloKey()
        let talk = try await talk(registering: key)
        let nonce = try await nonce(talk)
        fake.known.withLock { $0.removeAll() }
        let request = try Self.approved("session.stop", Self.stopArgs, nonce: nonce, signature: try key.sign(stopText(nonce)))
        #expect(await refusal(talk, request) == .notFound)
    }

    @Test func aNewConnectionDoesNotKnowTheOldNonces() async throws {
        defer { try? FileManager.default.removeItem(at: folder) }
        let key = try TestHelloKey()
        let old = try await talk(registering: key)
        let nonce = try await nonce(old)
        let fresh = try await talk(registering: key)
        let request = try Self.approved("session.stop", Self.stopArgs, nonce: nonce, signature: try key.sign(stopText(nonce)))
        #expect(await refusal(fresh, request) == .notAllowed)
    }
}
