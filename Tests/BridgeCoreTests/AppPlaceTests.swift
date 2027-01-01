import BridgeCore
import Foundation
import Testing

@Suite("De onde a Bridge foi aberta")
struct AppPlaceTests {
    @Test("num disco em que não se escreve, a Bridge não pode ficar")
    func readOnlyDiskGoesAway() {
        #expect(AppPlace.goesAway(URL(filePath: "/System/Library/CoreServices/Finder.app")))
    }

    @Test("numa pasta do Mac, ou onde não dá para saber, a Bridge abre")
    func ordinaryFolderStays() {
        #expect(!AppPlace.goesAway(FileManager.default.temporaryDirectory))
        #expect(!AppPlace.goesAway(URL(filePath: "/Applications")))
        #expect(!AppPlace.goesAway(URL(filePath: "/nao-existe/Bridge.app")))
    }
}
