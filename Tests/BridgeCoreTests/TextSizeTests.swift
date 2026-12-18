import Foundation
import Testing

@testable import BridgeCore

@Suite struct TextSizeTests {
    static let file = URL(filePath: #filePath)
        .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
        .appending(path: "Resources/\(TextSizeBook.fileName).json")

    let book = TextSizeBook.load(Self.file)

    @Test func theSwiftReadsTheFiveSizesOfTheFile() {
        #expect(book.default == "padrao")
        #expect(book.sizes.map(\.id) == ["pequeno", "padrao", "grande", "maior", "maximo"])
        #expect(book.sizes.map(\.scale) == [0.91, 1, 1.14, 1.27, 1.45])
        #expect(book.scale("padrao") == 1)
    }

    @Test func anUnknownOrMissingChoiceIsTheDefaultSizeAndFullMotion() {
        let choice = TextChoice(size: "gigante", motion: "devagar", book: book)
        #expect(choice.size == "padrao")
        #expect(choice.motion == .completo)
        #expect(book.scale(choice.size) == 1)
        #expect(TextChoice(book: book) == choice)
    }

    @Test func theChosenSizeAndMotionAreKept() {
        let choice = TextChoice(size: "maximo", motion: "reduzido", book: book)
        #expect(book.scale(choice.size) == 1.45)
        #expect(choice.motion == .reduzido)
    }

    @Test func theSystemReduceMotionAlwaysWins() {
        #expect(TextChoice(motion: "completo", book: book).reducesMotion(system: true))
        #expect(TextChoice(motion: "reduzido", book: book).reducesMotion(system: false))
        #expect(!TextChoice(motion: "completo", book: book).reducesMotion(system: false))
    }

    @Test func theDemoTakesTheSizeFromItsFlagAndNothingElse() {
        #expect(TextChoice.demo(["--demo", TextChoice.demoFlag, "maximo"], book: book).size == "maximo")
        #expect(TextChoice.demo(["--demo", TextChoice.demoFlag, "../x"], book: book).size == "padrao")
        #expect(TextChoice.demo(["--demo"], book: book) == TextChoice(book: book))
        #expect(TextChoice.demo(["--demo", TextChoice.demoMotionFlag, "reduzido"], book: book).motion == .reduzido)
        #expect(TextChoice.demo(["--demo", TextChoice.demoMotionFlag, "parado"], book: book).motion == .completo)
    }

    @Test func aFileOutOfShapeReadsAsNothing() throws {
        let repeated = #"{"default":"a","sizes":[{"id":"a","name":"A","scale":1},{"id":"a","name":"B","scale":1}]}"#
        let noDefault = #"{"default":"z","sizes":[{"id":"a","name":"A","scale":1}]}"#
        let huge = #"{"default":"a","sizes":[{"id":"a","name":"A","scale":9}]}"#
        for text in [repeated, noDefault, huge] {
            #expect(TextSizeBook.read(Data(text.utf8)) == nil)
        }
        #expect(TextSizeBook.load(nil).scale("qualquer") == 1)
    }
}
