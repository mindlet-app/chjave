import SwiftUI

/// A field of a form: a mono label above, the control in a quiet box. The
/// box in use gets a 2 point ink border, as in the mockups. `info` is what
/// its « i » says.
struct EditBox<Content: View>: View {
    let label: LocalizedStringKey
    var isFocused = false
    var info: LocalizedStringKey?
    @ViewBuilder let content: Content

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(spacing: 6) {
                SystemLabel(label)
                if let info { InfoButton(subject: label, text: info) }
            }
            content
                .padding(.horizontal, 12)
                .frame(maxWidth: .infinity, minHeight: 48, alignment: .leading)
                .background(Color.surface)
                .overlay {
                    Rectangle()
                        .strokeBorder(isFocused ? Color.ink : .hairline, lineWidth: isFocused ? 2 : 1)
                }
        }
    }
}
