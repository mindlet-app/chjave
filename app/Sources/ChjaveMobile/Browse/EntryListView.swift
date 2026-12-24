import ChjaveCore
import SwiftUI

/// Every entry, the most used first, with the search on top. Pull to sync.
/// Opened from a folder: its subfolders, then its own entries; the search
/// looks in all of them. The first screen begins with the spaces, when there
/// are some, and its search looks everywhere.
struct EntryListView: View {
    @Environment(VaultModel.self) private var vault
    @State private var query = ""
    @State private var isCreating = false
    @State private var isSettling = false
    @State private var isShowingSpace = false
    @State private var joining: JoinRequest?
    @State private var question: KeyQuestion?
    /// The folder the list is opened from, by its full path. "" is the store
    /// without its spaces.
    var folder: String?

    var body: some View {
        List {
            if vault.hasConflict {
                Section {
                    conflictBanner
                }
            }
            if let folder, !isSearching {
                SpaceKeysSection(space: folder, question: $question)
            }
            if folder == nil, !isSearching, !(vault.sharedSpaces + vault.absentSpaces).isEmpty {
                Section {
                    ForEach([""] + vault.sharedSpaces, id: \.self) { SpaceRow(space: $0) }
                    ForEach(vault.absentSpaces, id: \.self) { space in
                        AbsentSpaceRow(space: space) { joining = JoinRequest(name: space) }
                    }
                }
            }
            if !subfolders.isEmpty {
                Section {
                    ForEach(subfolders) { subfolder in
                        FolderRow(folder: subfolder)
                    }
                } header: {
                    header(SystemLabel("\(subfolders.count) folders"), count: entries.count)
                }
            }
            if subfolders.isEmpty || !hits.isEmpty {
                Section {
                    ForEach(hits, id: \.entry.path) { hit in
                        NavigationLink(value: Route.entry(hit.entry.path)) {
                            EntryRow(hit: hit, showsFolder: hit.entry.folder != folder)
                        }
                        .listRowBackground(Color.paper)
                    }
                } header: {
                    if isSearching {
                        header(SystemLabel("\(hits.count) results"), count: entries.count)
                    } else {
                        header(SystemLabel(folder == nil ? "Most used first" : "In this folder"), count: hits.count)
                    }
                }
            }
        }
        .listStyle(.plain)
        .scrollContentBackground(.hidden)
        .background(Color.paper)
        .overlay {
            if vault.entries.isEmpty, vault.syncActivity != .syncing {
                ContentUnavailableView("No entries yet", image: "Icons/folder", description: Text("Entries added on the Mac arrive at the next sync."))
            } else if hits.isEmpty, isSearching {
                ContentUnavailableView.search(text: query)
            }
        }
        .searchable(text: $query, placement: .navigationBarDrawer(displayMode: .always), prompt: Text("Search an entry"))
        .textInputAutocapitalization(.never)
        .autocorrectionDisabled()
        .refreshable { await vault.synchronize() }
        .navigationTitle(title)
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            if folder == nil {
                ToolbarItem(placement: .topBarLeading) {
                    Mark(size: 14)
                }
            }
            ToolbarItem(placement: .topBarTrailing) {
                Group {
                    if let folder { SpaceState(space: vault.space(of: folder)) } else { SyncState() }
                }
                .padding(.horizontal, 6)
            }
            ToolbarSpacer(.fixed, placement: .topBarTrailing)
            if let folder, vault.sharedSpaces.contains(folder) {
                ToolbarItem(placement: .topBarTrailing) {
                    Button {
                        isShowingSpace = true
                    } label: {
                        Label {
                            Text("About this space")
                        } icon: {
                            Icon(.Icons.user)
                        }
                    }
                }
            }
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
                .disabled(isWaiting)
            }
        }
        .sheet(isPresented: $isCreating) {
            EntryEditor(mode: .new(folder: folder ?? ""))
        }
        .sheet(isPresented: $isSettling) {
            ConflictView()
        }
        .sheet(isPresented: $isShowingSpace) {
            SpaceView(space: folder ?? "")
        }
        .sheet(item: $joining) { JoinSpaceView(vault: vault, name: $0.name) }
        .sheet(item: $question) { question in
            switch question {
            case .yours: WaitingSheet(space: folder ?? "")
            case .theirs(let offer, let isReader): CheckKeyView(folder: folder ?? "", offer: offer, isReader: isReader)
            }
        }
    }

    private var title: Text {
        guard let folder else { return Text(verbatim: "Chjave") }
        return folder.isEmpty ? Text("Personal") : Text(verbatim: FolderTree.name(of: folder))
    }

    /// Nobody in the space knows this key yet: nothing can be written there.
    private var isWaiting: Bool {
        folder.map { vault.waitingKey(in: vault.space(of: $0)) != nil } ?? false
    }

    private var isSearching: Bool {
        !query.trimmingCharacters(in: .whitespaces).isEmpty
    }

    /// The folders right under this one. Hidden by a search, which gives the
    /// entries they hold.
    private var subfolders: [FolderNode] {
        guard let folder, !isSearching else { return [] }
        return FolderTree.folders(in: folder, of: entries)
    }

    /// Every entry of the list, those of the subfolders included.
    private var entries: [Entry] {
        folder.map { vault.entries(in: $0) } ?? vault.entries
    }

    private var hits: [SearchHit] {
        if !isSearching {
            return entries
                .filter { folder == nil || $0.folder == folder }
                .map { SearchHit(entry: $0, namePositions: [], folderPositions: []) }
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

    private func header(_ title: SystemLabel, count: Int) -> some View {
        HStack {
            title
            Spacer()
            SystemLabel("\(count) entries")
        }
    }
}
