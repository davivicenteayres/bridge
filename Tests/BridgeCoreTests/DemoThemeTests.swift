import Testing
@testable import BridgeCore

@Suite struct DemoThemeTests {
    @Test func theThemeIsForcedOnlyInTheDemo() {
        #expect(DemoTheme.from(["KiwiBridge", "--demo", "--demo-dark"], demo: true) == .dark)
        #expect(DemoTheme.from(["KiwiBridge", "--demo", "--demo-light"], demo: true) == .light)
        #expect(DemoTheme.from(["KiwiBridge", "--demo"], demo: true) == nil)
        #expect(DemoTheme.from(["KiwiBridge", "--demo-dark"], demo: false) == nil)
    }

    @Test func darkWinsWhenBothAreAsked() {
        #expect(DemoTheme.from(["--demo-light", "--demo-dark"], demo: true) == .dark)
    }
}
