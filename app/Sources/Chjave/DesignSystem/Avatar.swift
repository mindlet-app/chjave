import SwiftUI

/// A person, as two letters in a square. Filled when it is you. On the
/// selected line it takes the colours of the selection.
struct Avatar: View {
    let initials: String
    var size: CGFloat = 20
    var solid = false
    var onSelection = false

    /// From "Ada Example <ada@example.com>": "AE".
    init(name: String, size: CGFloat = 20, solid: Bool = false, onSelection: Bool = false) {
        let words = name.split(separator: "<").first?.split(whereSeparator: { !$0.isLetter }) ?? []
        let letters = words.prefix(2).compactMap(\.first).map(String.init).joined().uppercased()
        initials = letters.isEmpty ? "?" : letters
        self.size = size
        self.solid = solid
        self.onSelection = onSelection
    }

    var body: some View {
        Text(verbatim: initials)
            .font(Theme.mono((size * 0.42).rounded(), weight: .semibold))
            .foregroundStyle(solid ? fill.text : line)
            .frame(width: size, height: size)
            .background(solid ? fill.background : Color.clear)
            .border(line, width: 1)
            .accessibilityHidden(true)
    }

    private var line: Color { onSelection ? .onHighlight : .ink }

    private var fill: (background: Color, text: Color) {
        onSelection ? (.onHighlight, .highlight) : (.inverse, .onInverse)
    }
}
