import ChjaveCore
import ChjaveKit
import SwiftUI

/// The confirmation before an entry is deleted.
///
/// It is confirmed with the key that asked for it, `⌘⌫`. `↵` does nothing
/// here: nothing is destroyed by reflex. The text is honest about what Git
/// keeps.
struct DeleteSheet: View {
    let model: ManagerModel
    let entry: Entry

    var body: some View {
        let hasHistory = model.vault.syncStatus?.isRepository == true
        let isSent = model.vault.syncStatus?.upstream != nil
        SheetFrame(kicker: .deleteKicker, title: Text(.deleteTitle(path: entry.path)), width: 600) {
            if isSent { DeletedForEveryone() }
            if model.files.entry == entry.path, !model.files.files.isEmpty {
                Text(.filesDeletedWith(count: model.files.files.count))
                    .font(Theme.sans(14, weight: .medium))
                    .foregroundStyle(Color.ink)
            }
            VStack(alignment: .leading, spacing: 14) {
                if hasHistory {
                    Fact(icon: .Icons.history, title: .deleteRecoverTitle, text: .deleteRecoverDetail)
                    Rule()
                    Fact(icon: .Icons.warn, title: .deleteKeptTitle, text: kept)
                } else {
                    Fact(icon: .Icons.warn, title: .deleteFinalTitle, text: .deleteFinalDetail)
                }
            }
            .padding(16)
            .background(Color.surface)
            .border(Color.hairline, width: 1)
        } info: {
            EmptyView()
        } buttons: {
            ActionButton(title: .editCancel, kind: .secondary, key: "ESC") { model.closeSheet() }
            ActionButton(title: .deleteConfirm, kind: .danger, key: "⌘⌫", icon: .Icons.trash) { model.confirmDelete() }
        }
    }

    /// Names the site when the entry says which one it is for.
    private var kept: LocalizedStringResource {
        guard model.detail.entry?.path == entry.path, let site = model.detail.secret?.url?.nonBlank else {
            return .deleteKeptDetail
        }
        return .deleteKeptDetailSite(site: site)
    }
}

/// What is deleted here is deleted for the others too. Said when the store
/// has a remote.
struct DeletedForEveryone: View {
    var body: some View {
        Text(.deleteLeadGit)
            .font(Theme.sans(14))
            .foregroundStyle(Color.ink)
            .fixedSize(horizontal: false, vertical: true)
    }
}

/// A fact to know before deciding: an icon, a title, a sentence.
struct Fact: View {
    let icon: ImageResource
    let title: LocalizedStringResource
    let text: LocalizedStringResource

    var body: some View {
        HStack(alignment: .top, spacing: 12) {
            Icon(icon).foregroundStyle(Color.ink).padding(.top, 2)
            VStack(alignment: .leading, spacing: 2) {
                Text(title).font(Theme.sans(13.5, weight: .semibold)).foregroundStyle(Color.ink)
                Text(text)
                    .font(Theme.sans(13))
                    .foregroundStyle(Color.secondaryInk)
                    .lineSpacing(3)
                    .fixedSize(horizontal: false, vertical: true)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
    }
}
