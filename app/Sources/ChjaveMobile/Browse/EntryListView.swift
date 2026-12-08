import ChjaveCore
import SwiftUI

/// Every entry, the most used first, with the search on top. Pull to sync.
struct EntryListView: View {
    @Environment(VaultModel.self) private var vault
    @State private var query = ""
    /// Only the entries of this folder, when the list is opened from one.
    var folder: String?

    var body: some View {
        List {
            Section {
                ForEach(hits, id: \.entry.path) { hit in
                    NavigationLink(value: EntryRoute(path: hit.entry.path)) {
                        EntryRow(entry: hit.entry, positions: hit.namePositions, showsFolder: folder == nil)
                    }
                    .listRowBackground(Color.paper)
                }
            } header: {
                header
            }
        }
        .listStyle(.plain)
        .scrollContentBackground(.hidden)
        .background(Color.paper)
        .overlay {
            if vault.entries.isEmpty, vault.syncActivity != .syncing {
                ContentUnavailableView("No entries yet", image: "Icons/folder", description: Text("Entries added on the Mac arrive at the next sync."))
            } else if hits.isEmpty, !query.isEmpty {
                ContentUnavailableView.search(text: query)
            }
        }
        .searchable(text: $query, prompt: Text("Search an entry"))
        .textInputAutocapitalization(.never)
        .autocorrectionDisabled()
        .refreshable { await vault.synchronize() }
        .navigationTitle(folder.map { Text(verbatim: $0) } ?? Text(verbatim: "Chjave"))
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            if folder == nil {
                ToolbarItem(placement: .topBarLeading) {
                    Mark(size: 14)
                }
            }
            ToolbarItem(placement: .topBarTrailing) {
                SyncState()
                    .padding(.horizontal, 6)
            }
        }
        .navigationDestination(for: EntryRoute.self) { route in
            EntryDetailView(path: route.path)
        }
    }

    private var entries: [Entry] {
        folder.map { vault.entries(in: $0) } ?? vault.entries
    }

    private var hits: [SearchHit] {
        let query = query.trimmingCharacters(in: .whitespaces)
        if query.isEmpty {
            return entries.map { SearchHit(entry: $0, namePositions: []) }
        }
        return searchEntries(entries: entries, query: query)
    }

    private var header: some View {
        HStack {
            if query.isEmpty {
                SystemLabel(folder == nil ? "Most used first" : "In this folder")
            } else {
                SystemLabel("\(hits.count) results")
            }
            Spacer()
            SystemLabel("\(entries.count) entries")
        }
        .listRowInsets(EdgeInsets(top: 0, leading: 20, bottom: 0, trailing: 20))
    }
}
