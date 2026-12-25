import SwiftUI

/// The public half of an SSH key made on this iPhone, to add to a
/// repository: shared or copied, never typed. `text` says what to do with it,
/// unless the repository already has it.
struct PublicKeyBox: View {
    let title: LocalizedStringKey
    let key: String
    var fingerprint: String?
    var text: LocalizedStringKey?

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            SystemLabel(title)
            HStack(spacing: 4) {
                Text(verbatim: key)
                    .font(.mono(13, weight: .regular))
                    .foregroundStyle(.ink)
                    .lineLimit(1)
                    .truncationMode(.middle)
                Spacer(minLength: 4)
                ShareLink(item: key) {
                    Icon(.Icons.exportFile)
                        .foregroundStyle(.ink)
                        .frame(width: 40, height: 40)
                }
                .accessibilityLabel(Text("Share the public key"))
                IconButton(icon: .Icons.copy, label: "Copy the public key") {
                    UIPasteboard.general.string = key
                }
            }
            .padding(.leading, 12)
            .background(Color.surface)
            .border(Color.hairline, width: 1)
            if let fingerprint {
                // Base64: its case matters, so no capitals here.
                Text(verbatim: fingerprint)
                    .font(.mono(11))
                    .foregroundStyle(.tertiaryInk)
                    .lineLimit(1)
                    .truncationMode(.middle)
            }
            if let text {
                Text(text)
                    .font(.inter(15))
                    .foregroundStyle(.secondaryInk)
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
    }
}
