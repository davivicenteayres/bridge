import BridgeCore
import Foundation
import Testing

@testable import KiwiBridge

@Suite("Tempos do Histórico") struct FormatTests {
    @Test func aShortPauseSaysHowLongItTookAndNotNow() {
        let start = Date(timeIntervalSince1970: 1_768_232_760)
        #expect(Format.span(start, start) == Words.Times.underMinute)
        #expect(Format.span(start, start.addingTimeInterval(59)) == Words.Times.underMinute)
        #expect(Format.span(start, start.addingTimeInterval(60)) == "1 min")
        #expect(Format.running(30) == Words.Times.justNow)
    }
}
