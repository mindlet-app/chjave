import SwiftUI

/// The two voices of the interface, as on the Mac: Inter carries what people
/// read, JetBrains Mono in capitals what the system says. On the iPhone both
/// follow Dynamic Type, from the size of the mockups.
extension Font {
    static func inter(_ size: Double, weight: Font.Weight = .regular, relativeTo style: Font.TextStyle = .body) -> Font {
        .custom("Inter", size: size, relativeTo: style).weight(weight)
    }

    static func mono(_ size: Double, weight: Font.Weight = .medium, relativeTo style: Font.TextStyle = .caption) -> Font {
        .custom("JetBrains Mono", size: size, relativeTo: style).weight(weight)
    }
}

/// A system label: small mono capitals, slightly spaced.
struct SystemLabel: View {
    private let text: Text
    private let color: Color

    init(_ key: LocalizedStringKey, color: Color = .secondaryInk) {
        self.text = Text(key)
        self.color = color
    }

    init(verbatim: String, color: Color = .secondaryInk) {
        self.text = Text(verbatim: verbatim)
        self.color = color
    }

    init(text: Text, color: Color = .secondaryInk) {
        self.text = text
        self.color = color
    }

    var body: some View {
        text
            .font(.mono(11))
            .textCase(.uppercase)
            .kerning(0.9)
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

/// A small bordered word: 2FA.
struct Tag: View {
    let text: LocalizedStringKey

    var body: some View {
        Text(text)
            .font(.mono(10))
            .textCase(.uppercase)
            .kerning(0.6)
            .foregroundStyle(.secondaryInk)
            .padding(.horizontal, 6)
            .padding(.vertical, 2)
            .border(Color.hairline, width: 1)
    }
}

/// An icon of the kit, tinted like text.
struct Icon: View {
    let image: ImageResource
    var size: Double = 18

    init(_ image: ImageResource, size: Double = 18) {
        self.image = image
        self.size = size
    }

    var body: some View {
        Image(image)
            .resizable()
            .frame(width: size, height: size)
            .accessibilityHidden(true)
    }
}

/// A thin bar that empties: the life left to a code or a copy.
struct ProgressBar: View {
    /// From 0 to 1.
    let fraction: Double
    var color: Color = .ink
    var track: Color = .hairline

    var body: some View {
        Rectangle()
            .fill(track)
            .frame(height: 3)
            .overlay {
                Rectangle()
                    .fill(color)
                    .scaleEffect(x: min(max(fraction, 0), 1), y: 1, anchor: .leading)
            }
            .accessibilityHidden(true)
    }
}
