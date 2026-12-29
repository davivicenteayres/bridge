import CryptoKit
import Foundation

let arguments = CommandLine.arguments
guard arguments.count == 3 else {
    print("uso: enclave create|sign ARQUIVO")
    exit(2)
}
let file = URL(fileURLWithPath: arguments[2])
let message = Data("prova-tunel: ordem de teste".utf8)

func short(_ key: P256.Signing.PublicKey) -> String {
    SHA256.hash(data: key.rawRepresentation).prefix(6).map { String(format: "%02x", $0) }.joined()
}

do {
    guard SecureEnclave.isAvailable else {
        print("sem Secure Enclave")
        exit(3)
    }
    if arguments[1] == "create" {
        var problem: Unmanaged<CFError>?
        guard let access = SecAccessControlCreateWithFlags(nil, kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly, .privateKeyUsage, &problem) else {
            print("sem controle de acesso: \(String(describing: problem?.takeRetainedValue()))")
            exit(4)
        }
        let started = ContinuousClock.now
        let key = try SecureEnclave.P256.Signing.PrivateKey(accessControl: access)
        try key.dataRepresentation.write(to: file, options: [.atomic])
        try FileManager.default.setAttributes([.posixPermissions: 0o600], ofItemAtPath: file.path)
        print("criou a chave \(short(key.publicKey)) em \(ContinuousClock.now - started); arquivo de \(key.dataRepresentation.count) bytes")
    } else {
        let key = try SecureEnclave.P256.Signing.PrivateKey(dataRepresentation: Data(contentsOf: file))
        var times: [Duration] = []
        for _ in 0..<50 {
            let started = ContinuousClock.now
            let signature = try key.signature(for: message)
            times.append(ContinuousClock.now - started)
            guard key.publicKey.isValidSignature(signature, for: message),
                !key.publicKey.isValidSignature(signature, for: message + Data([0]))
            else {
                print("assinatura errada")
                exit(5)
            }
        }
        times.sort()
        print("assinou 50 vezes com a chave \(short(key.publicKey)); p50 \(times[24]), p95 \(times[47])")
    }
} catch {
    print("falhou: \(error)")
    exit(1)
}
