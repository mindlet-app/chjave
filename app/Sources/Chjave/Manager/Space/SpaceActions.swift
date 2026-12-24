import AppKit
import ChjaveCore

/// Spaces: what the window can do with them.
extension ManagerModel {
    /// The blocks of the sidebar: the store without its spaces, then each
    /// space. Only one when nothing is shared: the sidebar stays as simple.
    struct SpaceBlock: Identifiable {
        /// "" for the store itself.
        let folder: String
        let lines: [FolderNode]

        var id: String { folder }
    }

    var spaceBlocks: [SpaceBlock] {
        let spaces = vault.sharedSpaces
        guard !spaces.isEmpty else {
            return [SpaceBlock(folder: "", lines: FolderTree.lines(of: vault.entries, open: openFolders))]
        }
        let bySpace = Dictionary(grouping: vault.entries) { vault.space(of: $0.folder) }
        return ([""] + spaces).map { space in
            SpaceBlock(
                folder: space,
                lines: FolderTree.lines(of: bySpace[space] ?? [], open: openFolders, under: space))
        }
    }

    /// Whether an entry belongs to a folder of the sidebar. "" there is the
    /// store without its spaces.
    func isIn(_ folder: String, _ entry: Entry) -> Bool {
        folder.isEmpty ? vault.space(of: entry.folder).isEmpty : FolderTree.contains(folder, entry.folder)
    }

    /// What a folder is called on screen: the store itself has no name.
    static func title(of folder: String) -> String {
        folder.isEmpty ? String(localized: .spacePersonal) : folder
    }

    // MARK: Adding one

    func openAddSpace(_ mode: AddSpaceModel.Mode) {
        guard screen == .main, sheet == nil, form == nil, importing == nil else { return }
        var folder = ""
        // From a folder that can become one: that folder.
        if mode == .share, case .folder(let current) = section, !current.isEmpty,
            vault.space(of: current).isEmpty || vault.sharedSpaces.contains(current)
        {
            folder = current
        }
        let add = AddSpaceModel(mode: mode, folder: folder, vault: vault)
        sheet = .addSpace(add)
        Task { await add.load() }
    }

    func confirmAddSpace() {
        guard case .addSpace(let add) = sheet, add.canConfirm else { return }
        Task {
            guard let folder = await add.confirm() else { return }
            if case .addSpace = sheet { sheet = nil }
            section = .folder(folder)
            // Already there: read again, it has a repository now.
            await folderDetail?.load()
            await journal.refresh()
        }
    }

    // MARK: Its people

    func openInvite() {
        guard canShare, let folderDetail, folderDetail.canAddPerson, let repository = folderDetail.repository else { return }
        sheet = .invite(InviteModel(folder: folderDetail.folder, repository: repository, vault: vault))
    }

    func confirmInvite() {
        guard case .invite(let invite) = sheet, invite.canConfirm else { return }
        Task {
            guard await invite.confirm() else { return }
            if case .invite = sheet { sheet = nil }
            await folderDetail?.loadMembers()
        }
    }

    /// Opens the check of a key found in the space: who asks to read it, or
    /// who already does and is not known here yet.
    func check(_ offer: KeyOffer) {
        guard canShare, let folderDetail else { return }
        let add = AddPersonModel(
            folder: folderDetail.folder, people: folderDetail.people,
            entryCount: vault.entries(decidedBy: folderDetail.folder).count, vault: vault)
        add.show(offer)
        sheet = .addPerson(add)
    }

    // MARK: Leaving

    func askLeaveSpace() {
        guard canShare, let folderDetail, folderDetail.isSpace else { return }
        sheet = .leaveSpace(LeaveSpaceModel(folder: folderDetail.folder, vault: vault))
    }

    func confirmLeaveSpace() {
        guard case .leaveSpace(let leave) = sheet else { return }
        Task {
            guard await leave.confirm() else { return }
            if case .leaveSpace = sheet { sheet = nil }
            section = .all
            await journal.refresh()
        }
    }

    /// Opens the repository of a space on GitHub.
    func openRepository() {
        guard let repository = folderDetail?.repository, let url = URL(string: "https://github.com/" + repository) else { return }
        NSWorkspace.shared.open(url)
    }
}
