import BridgeCore
import SwiftUI

struct LanguageRow: View {
    @AppStorage(LanguageChoice.key) private var kept: String?

    private var chosen: Binding<LanguageChoice> {
        if KiwiBridgeApp.isDemo { return .constant(Language.now == .pt ? .pt : .en) }
        return Binding(get: { kept.flatMap(LanguageChoice.init(rawValue:)) ?? .system }, set: { $0.choose() })
    }

    static func label(_ choice: LanguageChoice) -> String {
        switch choice {
        case .system: Words.LanguageCard.system
        case .pt: Words.LanguageCard.portuguese
        case .en: Words.LanguageCard.english
        }
    }

    var body: some View {
        HStack {
            Text(Words.LanguageCard.title)
            Spacer()
            Picker(Words.LanguageCard.title, selection: chosen) {
                ForEach(LanguageChoice.allCases, id: \.self) { Text(Self.label($0)).tag($0) }
            }
            .pickerStyle(.segmented)
            .labelsHidden()
            .fixedSize()
            .themeAccent()
        }
    }
}

struct Respoken: ViewModifier {
    @AppStorage(LanguageChoice.key) private var language: String?

    func body(content: Content) -> some View { content.id(language) }
}
