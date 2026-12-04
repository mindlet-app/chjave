import SwiftUI

/// A gauge made of segments: the strength of a password.
struct Meter: View {
    /// How many segments are filled.
    let value: Int
    var total = 4
    var label: LocalizedStringResource?

    var body: some View {
        HStack(spacing: 10) {
            HStack(spacing: 3) {
                ForEach(0..<total, id: \.self) { index in
                    Rectangle().fill(index < value ? Color.ink : Color.hairline).frame(width: 28, height: 4)
                }
            }
            .accessibilityHidden(true)
            if let label { SystemLabel(label) }
        }
    }
}
