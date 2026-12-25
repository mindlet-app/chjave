import ChjaveCore
import ChjaveKit
import SwiftUI

/// The folders of the store, as they are in the repository, one level at a
/// time: a folder opens on its subfolders, then on its own entries. Their
/// names are visible in Git; what they hold is encrypted.
///
/// With shared folders, one block per space, as on the Mac: « Personal »,
/// then each space with its own repository.
struct FoldersView: View {
    @Environment(PhoneVault.self) private var vault
    @State private var joining: JoinRequest?

    var body: some View {
        List {
            if vault.sharedSpaces.isEmpty {
                Section {
                    folders(in: "")
                } header: {
                    HStack {
                        SystemLabel("\(FolderTree.folders(in: "", of: vault.entries).count) folders")
                        Spacer()
                        SystemLabel("\(vault.entries.count) entries")
                    }
                }
            } else {
                ForEach([""] + vault.sharedSpaces, id: \.self) { space in
                    Section {
                        SpaceRow(space: space)
                        folders(in: space)
                            .listRowInsets(.leading, 44)
                    }
                }
            }
            Section {
                ForEach(vault.absentSpaces, id: \.self) { space in
                    AbsentSpaceRow(space: space) { joining = JoinRequest(name: space) }
                }
                Button {
                    joining = JoinRequest()
                } label: {
                    HStack(spacing: 12) {
                        Icon(.Icons.plus)
                        Text("Join a space")
                            .font(.inter(17, weight: .semibold))
                    }
                    .foregroundStyle(.ink)
                    .padding(.vertical, 10)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .contentShape(.rect)
                }
                .buttonStyle(.plain)
                .listRowBackground(Color.paper)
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
        .sheet(item: $joining) { JoinSpaceView(vault: vault, name: $0.name) }
    }

    private func folders(in space: String) -> some View {
        ForEach(FolderTree.folders(in: space, of: vault.entries(in: space))) { folder in
            FolderRow(folder: folder)
        }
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
