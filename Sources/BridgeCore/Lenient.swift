import Foundation

struct Lenient<Value: Decodable>: Decodable {
    let value: Value?

    init(from decoder: any Decoder) throws {
        value = try? Value(from: decoder)
    }
}

extension Array {
    func values<Value>() -> [Value] where Element == Lenient<Value> {
        compactMap(\.value)
    }
}

extension JSONDecoder {
    static func lenient<Value: Decodable>(_ type: Value.Type, from data: Data) -> Value? {
        try? JSONDecoder().decode(Value.self, from: data)
    }
}
