import SwiftUI

/// The two voices of the interface, and its fixed measures.
///
/// Inter carries what people read. JetBrains Mono, in capitals, carries what
/// the system says: labels, counts, keys. Colours live in Assets.xcassets,
/// each with a light and a dark value.
enum Theme {
    /// Outer margin of the panel.
    static let margin: CGFloat = 20
    /// Width of the floating panel, as in the mockups.
    static let panelWidth: CGFloat = 640

    static func sans(_ size: CGFloat, weight: Font.Weight = .regular) -> Font {
        .custom("Inter", fixedSize: size).weight(weight)
    }

    static func mono(_ size: CGFloat, weight: Font.Weight = .medium) -> Font {
        .custom("JetBrains Mono", fixedSize: size).weight(weight)
    }
}

/// A system label: small mono capitals, slightly spaced.
struct SystemLabel: View {
    let text: Text
    var color: Color = .secondaryInk

    init(_ key: LocalizedStringKey, color: Color = .secondaryInk) {
        self.text = Text(key)
        self.color = color
    }

    init(verbatim: String, color: Color = .secondaryInk) {
        self.text = Text(verbatim: verbatim)
        self.color = color
    }

    var body: some View {
        text
            .font(Theme.mono(10.5))
            .textCase(.uppercase)
            .kerning(0.84)
            .foregroundStyle(color)
            .lineLimit(1)
    }
}

/// A 1 point line. `strong` uses the ink, otherwise the quiet hairline.
struct Rule: View {
    var strong = false

    var body: some View {
        Rectangle()
            .fill(strong ? Color.ink : Color.hairline)
            .frame(height: 1)
    }
}
