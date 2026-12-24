import SwiftUI

/// A field of a form: a mono label above, the control in a quiet box. The
/// box in use gets a 2 point ink border, as in the mockups.
struct EditBox<Content: View>: View {
    let label: LocalizedStringKey
    var isFocused = false
    @ViewBuilder let content: Content

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            SystemLabel(label)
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
