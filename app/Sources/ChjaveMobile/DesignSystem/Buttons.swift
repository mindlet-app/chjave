import SwiftUI

/// The buttons of Chjave: square corners, a full colour for the action about
/// to happen, a border for the others. 52 points high, easy to reach.
struct ChjaveButtonStyle: ButtonStyle {
    enum Kind {
        /// The action about to happen: the accent.
        case primary
        /// Bordered with ink.
        case secondary
        /// Bordered in brick: what removes.
        case danger
    }

    var kind: Kind = .primary
    @Environment(\.isEnabled) private var isEnabled

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(.inter(17, weight: .medium))
            .foregroundStyle(foreground)
            .frame(maxWidth: .infinity, minHeight: 52)
            .padding(.horizontal, 12)
            .background(background)
            .border(border, width: kind == .primary ? 0 : 1)
            .opacity(isEnabled ? (configuration.isPressed ? 0.75 : 1) : 0.4)
            .contentShape(.rect)
    }

    private var foreground: Color {
        switch kind {
        case .primary: .onHighlight
        case .secondary: .ink
        case .danger: .danger
        }
    }

    private var background: Color {
        kind == .primary ? .highlight : .clear
    }

    private var border: Color {
        kind == .danger ? .danger : .ink
    }
}

extension ButtonStyle where Self == ChjaveButtonStyle {
    static var chjave: ChjaveButtonStyle { ChjaveButtonStyle() }
    static func chjave(_ kind: ChjaveButtonStyle.Kind) -> ChjaveButtonStyle { ChjaveButtonStyle(kind: kind) }
}

/// A link under a button: underlined text, no frame.
struct TextLinkStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(.inter(15))
            .underline()
            .foregroundStyle(.ink)
            .frame(minHeight: 44)
            .opacity(configuration.isPressed ? 0.6 : 1)
            .contentShape(.rect)
    }
}

extension ButtonStyle where Self == TextLinkStyle {
    static var textLink: TextLinkStyle { TextLinkStyle() }
}

/// A square button with one icon of the kit, bordered: copy, reveal, open.
struct IconButton: View {
    let icon: ImageResource
    let label: LocalizedStringKey
    var bordered = true
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            Icon(icon, size: 18)
                .foregroundStyle(.ink)
                .frame(width: 40, height: 40)
                .border(bordered ? Color.hairline : .clear, width: 1)
                .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .frame(minWidth: 44, minHeight: 44)
        .accessibilityLabel(Text(label))
    }
}
