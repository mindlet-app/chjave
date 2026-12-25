import SwiftUI

/// The "i" beside a label, for what is worth knowing but not worth reading
/// each time. The words are out of sight until someone asks for them.
///
/// A line under a field is for an error, a state or a loss: everything else
/// goes here, or nowhere.
struct InfoButton: View {
    let text: LocalizedStringResource

    @State private var isShown = false
    @State private var id = UUID()

    init(_ text: LocalizedStringResource) { self.text = text }

    var body: some View {
        Button {
            isShown.toggle()
        } label: {
            Icon(.Icons.info, size: 13)
                .foregroundStyle(isShown ? Color.ink : Color.secondaryInk)
                // Easy to hit, without pushing the label it sits beside.
                .padding(6)
                .contentShape(Rectangle())
                .padding(-6)
        }
        .buttonStyle(PressedStyle())
        .popover(isPresented: $isShown, arrowEdge: .bottom) {
            Text(text)
                .font(Theme.sans(13))
                .foregroundStyle(Color.ink)
                .lineSpacing(3)
                .fixedSize(horizontal: false, vertical: true)
                .frame(width: 280, alignment: .leading)
                .padding(14)
        }
        .onChange(of: isShown) {
            if isShown { OpenInfo.opened(id) { isShown = false } } else { OpenInfo.closed(id) }
        }
        .onDisappear { OpenInfo.closed(id) }
        .accessibilityLabel(Text(.infoLabel))
        .accessibilityHint(Text(text))
    }
}

/// The words of an "i" on screen, if any. They float over the window and
/// leave it the keyboard: `ESC` has to close them first, not the form behind
/// with what was typed in it (see `KeyedWindow`).
@MainActor
enum OpenInfo {
    private static var current: (id: UUID, close: () -> Void)?

    static func opened(_ id: UUID, close: @escaping () -> Void) { current = (id, close) }

    static func closed(_ id: UUID) {
        if current?.id == id { current = nil }
    }

    /// False when there was nothing to close.
    static func close() -> Bool {
        guard let current else { return false }
        self.current = nil
        current.close()
        return true
    }
}
