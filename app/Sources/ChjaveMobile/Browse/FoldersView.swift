import ChjaveCore
import SwiftUI

/// The folders of the store, as they are in the repository, one level at a
/// time: a folder opens on its subfolders, then on its own entries. Their
/// names are visible in Git; what they hold is encrypted.
struct FoldersView: View {
    @Environment(VaultModel.self) private var vault
    /// The screens pushed over the first level.
    @State private var path: [Route] = []

    var body: some View {
        let folders = FolderTree.folders(in: "", of: vault.entries)
        NavigationStack(path: $path) {
            List {
                Section {
                    ForEach(folders) { folder in
                        FolderRow(folder: folder)
                    }
                } header: {
                    HStack {
                        SystemLabel("\(folders.count) folders")
                        Spacer()
                        SystemLabel("\(vault.entries.count) entries")
                    }
                } footer: {
                    Text("A folder is a directory of your repository. Its name is visible in Git; its content is encrypted.")
                        .font(.inter(14, relativeTo: .footnote))
                        .foregroundStyle(.secondaryInk)
                        .padding(.top, 12)
                        .listRowBackground(Color.paper)
                        .listRowSeparator(.hidden)
                }
            }
            .listStyle(.plain)
            .scrollContentBackground(.hidden)
            .background(Color.paper)
            .refreshable { await vault.synchronize() }
            .navigationTitle("Folders")
            .navigationBarTitleDisplayMode(.inline)
            .routed()
        }
        .onChange(of: vault.entries) { leaveEmptyFolders() }
        .onChange(of: path) { leaveEmptyFolders() }
    }

    /// A folder only exists through its entries: when the last one goes
    /// (deleted, moved, or by a sync), its screen gives way to the folder
    /// above. An entry open over it stays: its folder waits below.
    private func leaveEmptyFolders() {
        let kept = path.dropLast(while: { route in
            guard case .folder(let folder) = route else { return false }
            return vault.entries(in: folder).isEmpty
        })
        if kept.count < path.count { path = kept }
    }
}

/// One folder of a list: its own name, and how many entries it holds, those
/// of its subfolders included.
struct FolderRow: View {
    let folder: FolderNode

    var body: some View {
        NavigationLink(value: Route.folder(folder.path)) {
            HStack(spacing: 12) {
                Icon(.Icons.folder)
                    .foregroundStyle(.secondaryInk)
                VStack(alignment: .leading, spacing: 3) {
                    Text(verbatim: folder.name)
                        .font(.inter(17, weight: .semibold))
                        .foregroundStyle(.ink)
                        .lineLimit(1)
                    SystemLabel("\(folder.count) entries")
                }
            }
            .padding(.vertical, 6)
        }
        .listRowBackground(Color.paper)
    }
}

extension FolderTree {
    /// The folders right under `folder`, those of the first level for "".
    static func folders(in folder: String, of entries: [Entry]) -> [FolderNode] {
        lines(of: entries, open: Set(lineage(of: folder))).filter { parent(of: $0.path) == folder }
    }
}

extension Array {
    /// Without its last elements, as long as they satisfy `condition`.
    fileprivate func dropLast(while condition: (Element) -> Bool) -> [Element] {
        var kept = self
        while let last = kept.last, condition(last) { kept.removeLast() }
        return kept
    }
}
