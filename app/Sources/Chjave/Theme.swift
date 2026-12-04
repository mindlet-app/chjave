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
    /// Height of one line of the list.
    static let rowHeight: CGFloat = 44
    /// The list shows seven lines, with a 1 point line between them.
    static let listHeight: CGFloat = rowHeight * 7 + 6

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

/// A keyboard key, drawn as a small bordered box.
struct KeyCap: View {
    let key: String

    var body: some View {
        Text(verbatim: key)
            .font(Theme.mono(10))
            .foregroundStyle(Color.ink)
            .padding(.horizontal, 5)
            .padding(.vertical, 1)
            .border(Color.ink, width: 1)
    }
}

/// A key and what it does, as in the footer: `ESC` close.
struct KeyHint: View {
    let key: String
    let action: LocalizedStringKey

    var body: some View {
        HStack(spacing: 6) {
            KeyCap(key: key)
            SystemLabel(action)
        }
    }
}

/// The provisional sign of Chjave: a dark square with a green heart.
/// It keeps its colours in both themes; in the dark one a light edge
/// separates it from the background.
struct Mark: View {
    var size: CGFloat = 12

    var body: some View {
        Rectangle()
            .fill(Color.onHighlight)
            .frame(width: size, height: size)
            .overlay(Rectangle().fill(Color.highlight).frame(width: size / 2, height: size / 2))
            .border(Color.ink, width: 1)
            .accessibilityHidden(true)
    }
}
