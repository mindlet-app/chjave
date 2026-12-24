import SwiftUI

/// After a copy: what is in the clipboard, of which entry, and for how long.
/// iOS empties it at the end; the button empties it now.
struct CopyBanner: View {
    @Environment(VaultModel.self) private var vault
    let notice: CopyNotice

    var body: some View {
        TimelineView(.periodic(from: .now, by: 1)) { context in
            let left = max(0, Int(notice.until.timeIntervalSince(context.date).rounded(.up)))
            HStack(spacing: 10) {
                Rectangle()
                    .fill(Color.highlight)
                    .frame(width: 8, height: 8)
                    .accessibilityHidden(true)
                VStack(alignment: .leading, spacing: 1) {
                    SystemLabel(title, color: .ink)
                    Text("\(notice.path) · cleared in \(left) s")
                        .font(.inter(13, relativeTo: .footnote))
                        .foregroundStyle(.secondaryInk)
                        .lineLimit(1)
                        // Deep in folders, the name and the delay stay.
                        .truncationMode(.head)
                        .monospacedDigit()
                }
                Spacer(minLength: 0)
                Button("Clear", action: vault.clearClipboard)
                    .font(.inter(14, weight: .medium))
                    .foregroundStyle(.ink)
            }
            .padding(.horizontal, 16)
            .onChange(of: left == 0) { _, ended in
                if ended { vault.notice = nil }
            }
        }
        .accessibilityElement(children: .combine)
    }

    private var title: LocalizedStringKey {
        switch notice.kind {
        case .password: "Password copied"
        case .code: "2FA code copied"
        case .username: "Username copied"
        case .address: "Address copied"
        }
    }
}
