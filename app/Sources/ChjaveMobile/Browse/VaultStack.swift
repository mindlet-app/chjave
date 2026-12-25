import ChjaveKit
import SwiftUI

/// The stack of a tab that browses the vault: its first screen, then the
/// folders and the entries opened over it.
struct VaultStack<Root: View>: View {
    @Environment(PhoneVault.self) private var vault
    @State private var path: [Route] = []
    @ViewBuilder let root: Root

    var body: some View {
        NavigationStack(path: $path) {
            root.routed()
        }
        .onChange(of: vault.entries) { leaveEmptyFolders() }
        .onChange(of: vault.sharedSpaces) { leaveEmptyFolders() }
        .onChange(of: path) { leaveEmptyFolders() }
    }

    /// A folder only exists through its entries: when the last one goes
    /// (deleted, moved, or by a sync), its screen gives way to the folder
    /// above. A space exists by itself, until it leaves this iPhone. An
    /// entry open over it stays: its folder waits below.
    private func leaveEmptyFolders() {
        var kept = path
        while case .folder(let folder)? = kept.last, isGone(folder) { kept.removeLast() }
        if kept.count < path.count { path = kept }
    }

    private func isGone(_ folder: String) -> Bool {
        !folder.isEmpty && !vault.sharedSpaces.contains(folder) && vault.entries(in: folder).isEmpty
    }
}
