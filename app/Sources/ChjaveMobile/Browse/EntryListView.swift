import ChjaveCore
import SwiftUI

/// Every entry, the most used first, with the search on top. Pull to sync.
struct EntryListView: View {
    @Environment(VaultModel.self) private var vault
    @State private var query = ""
    @State private var isCreating = false
    @State private var isSettling = false
    /// Only the entries of this folder, when the list is opened from one.
    var folder: String?

    var body: some View {
        List {
            if vault.hasConflict {
                Section {
                    conflictBanner
                }
            }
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
            ToolbarSpacer(.fixed, placement: .topBarTrailing)
            ToolbarItem(placement: .topBarTrailing) {
                Button {
                    isCreating = true
                } label: {
                    Label {
                        Text("New entry")
                    } icon: {
                        Icon(.Icons.plus)
                    }
                }
            }
        }
        .sheet(isPresented: $isCreating) {
            EntryEditor(mode: .new(folder: folder ?? ""))
        }
        .sheet(isPresented: $isSettling) {
            ConflictView()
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

    /// The sync stopped on a conflict: said at the top of the list, where it
    /// cannot be missed, and settled from here.
    private var conflictBanner: some View {
        Button {
            isSettling = true
        } label: {
            HStack(spacing: 12) {
                Icon(.Icons.warn)
                    .foregroundStyle(.danger)
                VStack(alignment: .leading, spacing: 2) {
                    Text("An entry changed here and elsewhere")
                        .font(.inter(16, weight: .semibold))
                        .foregroundStyle(.ink)
                    Text("Nothing is sent until you choose what stays.")
                        .font(.inter(14))
                        .foregroundStyle(.secondaryInk)
                }
                Spacer(minLength: 8)
                Icon(.Icons.right, size: 14)
                    .foregroundStyle(.ink)
            }
            .padding(14)
            .background(Color.surface)
            .overlay(alignment: .leading) {
                Rectangle().fill(Color.danger).frame(width: 3)
            }
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .listRowInsets(EdgeInsets(top: 8, leading: 20, bottom: 8, trailing: 20))
        .listRowSeparator(.hidden)
        .listRowBackground(Color.paper)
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
