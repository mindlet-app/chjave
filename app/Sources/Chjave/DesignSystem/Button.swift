import SwiftUI

/// How much a button weighs on the screen.
enum ButtonKind {
    /// Filled: the one action the screen is about.
    case primary
    /// Bordered: the other choice.
    case secondary
    /// Text only: a way out that should not draw the eye.
    case ghost
    /// Bordered in red: it removes something.
    case danger
}

enum ButtonSize {
    case small, medium, large

    var font: CGFloat { [.small: 12, .medium: 13, .large: 15][self] ?? 13 }
    var padding: EdgeInsets {
        switch self {
        case .small: EdgeInsets(top: 5, leading: 10, bottom: 5, trailing: 10)
        case .medium: EdgeInsets(top: 8, leading: 14, bottom: 8, trailing: 14)
        case .large: EdgeInsets(top: 13, leading: 18, bottom: 13, trailing: 18)
        }
    }
}

/// A button of the kit: square, with its key drawn inside.
///
/// The key is only drawn here. The window is what listens to the keyboard
/// (see `ManagerModel.handle`), so a button and its shortcut always run the
/// same action.
struct ActionButton: View {
    let title: LocalizedStringResource
    var kind: ButtonKind = .primary
    var size: ButtonSize = .medium
    var key: String?
    var icon: ImageResource?
    let action: () -> Void

    @Environment(\.isEnabled) private var isEnabled

    var body: some View {
        Button(action: action) {
            HStack(spacing: 8) {
                if let icon { Icon(icon) }
                Text(title)
                    .font(Theme.sans(size.font, weight: .medium))
                    .lineLimit(1)
                if let key { KeyCap(key: key, color: foreground) }
            }
            .foregroundStyle(foreground)
            .padding(size.padding)
            .background(fill)
            .border(border, width: 1)
            .contentShape(Rectangle())
        }
        .buttonStyle(PressedStyle())
    }

    private var foreground: Color {
        guard isEnabled else { return .tertiaryInk }
        return switch kind {
        case .primary: .onInverse
        case .secondary, .ghost: .ink
        case .danger: .danger
        }
    }

    private var fill: Color {
        guard isEnabled else { return kind == .ghost ? .clear : .surface }
        return kind == .primary ? .inverse : .clear
    }

    private var border: Color {
        guard isEnabled else { return .clear }
        return switch kind {
        case .primary, .ghost: .clear
        case .secondary: .ink
        case .danger: .danger
        }
    }
}

/// An action at the end of a line: an icon, a label in the system voice,
/// its key. `RÉVÉLER ⌘R`.
struct RowAction: View {
    let label: LocalizedStringResource
    let key: String
    var icon: ImageResource?
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            HStack(spacing: 6) {
                if let icon { Icon(icon).foregroundStyle(Color.secondaryInk) }
                SystemLabel(label)
                KeyCap(key: key)
            }
            // Never cut: what stands beside it makes room.
            .fixedSize()
            .contentShape(Rectangle())
        }
        .buttonStyle(PressedStyle())
    }
}

/// A key hint that can also be clicked: the footer's `⌘E` EDIT.
struct KeyHintButton: View {
    let key: String
    let label: LocalizedStringResource
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            KeyHint(key: key, action: label).contentShape(Rectangle())
        }
        .buttonStyle(PressedStyle())
    }
}

/// The only feedback a click needs here: the control dims while pressed.
struct PressedStyle: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label.opacity(configuration.isPressed ? 0.6 : 1)
    }
}
