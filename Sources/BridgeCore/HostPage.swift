import Foundation

public struct HostAccounts: Sendable, Equatable {
    static let ticketLength = 64
    let address: String

    public init?(_ address: String?) {
        guard let address, address.hasPrefix("https://"), !address.hasSuffix("/"), let parts = URLComponents(string: address),
            parts.host?.isEmpty == false, parts.user == nil, parts.password == nil, parts.path.isEmpty, parts.query == nil, parts.fragment == nil
        else { return nil }
        self.address = address
    }

    func page(_ text: String) -> URL? {
        let start = "\(address)/go/"
        guard text.utf8.starts(with: start.utf8) else { return nil }
        let ticket = text.utf8.dropFirst(start.utf8.count)
        guard ticket.count == Self.ticketLength,
            ticket.allSatisfy({ (UInt8(ascii: "0")...UInt8(ascii: "9")).contains($0) || (UInt8(ascii: "a")...UInt8(ascii: "f")).contains($0) })
        else { return nil }
        return URL(string: text)
    }
}

extension HostRequest {
    var opensAPage: Bool {
        switch self {
        case .login, .deleteAccount: true
        default: false
        }
    }
}
