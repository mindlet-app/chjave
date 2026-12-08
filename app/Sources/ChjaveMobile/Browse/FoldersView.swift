import SwiftUI

/// The folders of the store, as they are in the repository. Their names are
/// visible in Git; what they hold is encrypted.
struct FoldersView: View {
    @Environment(VaultModel.self) private var vault

    var body: some View {
        List {
            Section {
                ForEach(vault.folders, id: \.name) { folder in
                    NavigationLink(value: FolderRoute(name: folder.name)) {
                        HStack(spacing: 12) {
                            Icon(.Icons.folder)
                                .foregroundStyle(.secondaryInk)
                            VStack(alignment: .leading, spacing: 3) {
                                Text(verbatim: folder.name)
                                    .font(.inter(17, weight: .semibold))
                                    .foregroundStyle(.ink)
                                SystemLabel("\(folder.count) entries")
                            }
                        }
                        .padding(.vertical, 6)
                    }
                    .listRowBackground(Color.paper)
                }
            } header: {
                HStack {
                    SystemLabel("\(vault.folders.count) folders")
                    Spacer()
                    SystemLabel("\(vault.entries.count) entries")
                }
            } footer: {
                Text("A folder is a directory of your repository. Its name is visible in Git; its content is encrypted.")
                    .font(.inter(14, relativeTo: .footnote))
                    .foregroundStyle(.secondaryInk)
                    .padding(.top, 12)
            }
        }
        .listStyle(.plain)
        .scrollContentBackground(.hidden)
        .background(Color.paper)
        .refreshable { await vault.synchronize() }
        .navigationTitle("Folders")
        .navigationBarTitleDisplayMode(.inline)
        .navigationDestination(for: FolderRoute.self) { route in
            EntryListView(folder: route.name)
        }
    }
}
