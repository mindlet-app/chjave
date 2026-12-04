import ChjaveCore
import SwiftUI

/// The list of entries: a header, one row per entry, a footer.
struct EntryListView: View {
    let store: StoreModel

    var body: some View {
        VStack(spacing: 0) {
            header
            Rule(strong: true)
            content
            Rule(strong: true)
            footer
        }
        .frame(width: Theme.panelWidth)
        .background(Color.paper)
        .task { await store.reload() }
    }

    private var header: some View {
        HStack(spacing: 12) {
            Text(verbatim: "›").font(Theme.mono(18))
            Text(verbatim: "Chjave").font(Theme.sans(17, weight: .medium))
            Spacer()
            SystemLabel("\(store.entries.count) entries")
        }
        .foregroundStyle(Color.ink)
        .padding(.horizontal, Theme.margin)
        .frame(height: 56)
    }

    @ViewBuilder
    private var content: some View {
        if let failure = store.failure {
            message(title: "The password store cannot be read.", detail: Text(verbatim: failure))
        } else if store.entries.isEmpty {
            message(title: "Your password store is empty.", detail: Text("Add an entry with pass, it will show up here."))
        } else {
            ScrollView {
                VStack(spacing: 0) {
                    ForEach(Array(store.entries.enumerated()), id: \.element.path) { index, entry in
                        if index > 0 {
                            Rule().padding(.horizontal, Theme.margin)
                        }
                        EntryRow(number: index + 1, entry: entry)
                    }
                }
            }
            .frame(maxHeight: 44 * 9)
            .fixedSize(horizontal: false, vertical: true)
        }
    }

    private var footer: some View {
        HStack {
            SystemLabel(verbatim: store.storeURL.path(percentEncoded: false).replacingOccurrences(
                of: FileManager.default.homeDirectoryForCurrentUser.path(percentEncoded: false), with: "~/"))
            Spacer()
        }
        .padding(.horizontal, Theme.margin)
        .frame(height: 36)
        .background(Color.surface)
    }

    private func message(title: LocalizedStringKey, detail: Text) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            Text(title).font(Theme.sans(20, weight: .medium)).foregroundStyle(Color.ink)
            detail.font(Theme.sans(14)).foregroundStyle(Color.secondaryInk)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.horizontal, Theme.margin)
        .padding(.vertical, 36)
    }
}

/// One line of the list: its number, its folder, its name.
struct EntryRow: View {
    let number: Int
    let entry: Entry

    var body: some View {
        HStack(spacing: 12) {
            SystemLabel(verbatim: String(format: "%02d", number))
                .frame(width: 22, alignment: .leading)
            SystemLabel(verbatim: entry.folder)
                .frame(width: 84, alignment: .leading)
            Text(verbatim: entry.name)
                .font(Theme.sans(14, weight: .medium))
                .foregroundStyle(Color.ink)
            Spacer()
        }
        .padding(.horizontal, Theme.margin)
        .frame(height: 44)
    }
}
