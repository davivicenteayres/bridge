import Foundation

enum LoginAccount: String, Sendable { case github, google }

struct LoginDoor: Sendable {
    var enter: @Sendable (LoginAccount) async throws -> Void

    static var current: LoginDoor? {
        #if DEBUG
            TestLogin.door
        #else
            nil
        #endif
    }
}
