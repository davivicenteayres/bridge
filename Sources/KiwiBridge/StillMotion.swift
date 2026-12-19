import SwiftUI

extension EnvironmentValues {
    @Entry var stillMotion = false
}

struct Moving<Value: Equatable>: ViewModifier {
    @Environment(\.stillMotion) private var still

    let animation: Animation
    let value: Value

    func body(content: Content) -> some View {
        content.animation(still ? nil : animation, value: value)
    }
}

struct SymbolSwap: ViewModifier {
    @Environment(\.stillMotion) private var still

    func body(content: Content) -> some View {
        content.contentTransition(still ? .identity : .symbolEffect(.replace))
    }
}

extension View {
    func moving(_ animation: Animation, value: some Equatable) -> some View {
        modifier(Moving(animation: animation, value: value))
    }

    func symbolSwap() -> some View {
        modifier(SymbolSwap())
    }
}
