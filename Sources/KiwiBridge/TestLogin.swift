#if DEBUG
    import Foundation

    enum TestLogin {
        static let mark = "bridge-test-login-never-ships"

        static let door = LoginDoor { account in
            UserDefaults.standard.register(defaults: [mark: account.rawValue])
        }
    }
#endif
