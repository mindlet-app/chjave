import SwiftUI

/// A person, as two letters in a square. Filled when it is you.
struct Avatar: View {
    let initials: String
    var size: CGFloat = 20
    var solid = false

    /// From "Ada Example <ada@example.com>": "AE".
    init(name: String, size: CGFloat = 20, solid: Bool = false) {
        let words = name.split(separator: "<").first?.split(whereSeparator: { !$0.isLetter }) ?? []
        let letters = words.prefix(2).compactMap(\.first).map(String.init).joined().uppercased()
        initials = letters.isEmpty ? "?" : letters
        self.size = size
        self.solid = solid
    }

    var body: some View {
        Text(verbatim: initials)
            .font(Theme.mono((size * 0.42).rounded(), weight: .semibold))
            .foregroundStyle(solid ? Color.onInverse : Color.ink)
            .frame(width: size, height: size)
            .background(solid ? Color.inverse : Color.clear)
            .border(Color.ink, width: 1)
            .accessibilityHidden(true)
    }
}
