import SwiftUI

/// The « i » beside a title: what helps, for who asks. It opens a small
/// bubble. What is needed to go on is never behind it.
struct InfoButton: View {
    /// What it is about: the title it is beside, for VoiceOver.
    let subject: LocalizedStringKey
    let text: LocalizedStringKey
    /// Something to type on the Mac, copied on its own.
    var command: String?

    @State private var isShown = false

    var body: some View {
        Button {
            isShown = true
        } label: {
            Icon(.Icons.info, size: 14)
                .foregroundStyle(.secondaryInk)
                .frame(width: 44, height: 44)
                .contentShape(.rect)
        }
        .buttonStyle(.plain)
        // Easy to touch, without moving the line it is on.
        .padding(-15)
        .accessibilityLabel(Text("More about: \(Text(subject))"))
        .popover(isPresented: $isShown, arrowEdge: .top) {
            VStack(alignment: .leading, spacing: 10) {
                Text(text)
                    .font(.inter(15))
                if let command {
                    Text(verbatim: command)
                        .font(.mono(13, weight: .regular, relativeTo: .body))
                        .textSelection(.enabled)
                }
            }
            .foregroundStyle(.ink)
            // Not the capitals of the header it may be in.
            .textCase(nil)
            .fixedSize(horizontal: false, vertical: true)
            // A set width: the bubble takes its height from it.
            .frame(width: 270, alignment: .leading)
            .padding(16)
            .presentationCompactAdaptation(.popover)
        }
    }
}
