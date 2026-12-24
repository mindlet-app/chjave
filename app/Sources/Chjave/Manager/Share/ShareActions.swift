import AppKit
import ChjaveCore
import UniformTypeIdentifiers

/// Who can decrypt a folder, and changing that.
extension ManagerModel {
    /// Shows the folder of the sidebar for itself, in place of an entry.
    func showFolder() {
        guard case .folder(let folder) = section, screen == .main else { return }
        let model = lastFolder?.folder == folder ? lastFolder! : FolderModel(folder: folder, vault: vault)
        if model === lastFolder, let selection { model.comeBack(from: selection) }
        folderDetail = model
        lastFolder = model
        select(nil)
        detail.show(nil)
        Task { await model.load() }
    }

    /// The folder whose people the sheets change: the one on screen.
    private var currentFolder: String? {
        if case .folder(let folder) = section { return folder }
        return nil
    }

    var canShare: Bool {
        screen == .main && sheet == nil && form == nil && history == nil && importing == nil && currentFolder != nil
    }

    /// `⌘⇧A`: the three steps to add someone.
    func openAddPerson() {
        guard canShare, let folder = currentFolder, !folder.isEmpty else { return }
        if folderDetail == nil { showFolder() }
        guard folderDetail?.canAddPerson != false else { return }
        // On GitHub, a person is invited: their key then comes by itself.
        if folderDetail?.repository != nil { return openInvite() }
        let people = folderDetail?.people ?? []
        sheet = .addPerson(
            AddPersonModel(folder: folder, people: people, entryCount: vault.entries(decidedBy: folder).count, vault: vault))
    }

    /// Asks for the file of a public key, over the window.
    func chooseKeyFile() {
        guard case .addPerson(let add) = sheet, add.step == .key else { return }
        let panel = NSOpenPanel()
        panel.allowsMultipleSelection = false
        panel.canChooseDirectories = false
        panel.message = String(localized: .shareAddPanelMessage)
        let open: (NSApplication.ModalResponse) -> Void = { response in
            guard response == .OK, let url = panel.url else { return }
            add.readFile(url)
        }
        if let window = NSApp.keyWindow {
            panel.beginSheetModal(for: window, completionHandler: open)
        } else {
            panel.begin(completionHandler: open)
        }
    }

    func confirmAddPerson() {
        guard case .addPerson(let add) = sheet, add.canConfirm else { return }
        Task {
            // Every entry is decrypted before being encrypted again.
            guard await services.lock.ensureUnlocked() else { return }
            if await add.confirm() != nil {
                if case .addPerson = sheet { sheet = nil }
                await folderDetail?.load()
                await journal.refresh()
            }
        }
    }

    /// `⌘⌫` on a person: what taking them off means, and the passwords to
    /// change.
    func askRemovePerson() {
        guard canShare, let folder = currentFolder, let folderDetail, let person = folderDetail.selectedPerson,
            folderDetail.canRemove(person)
        else { return }
        let remove = RemovePersonModel(
            folder: folder, person: person, entries: vault.entries(decidedBy: folder), vault: vault,
            read: { [weak self] path in
                guard let self else { throw Locked() }
                return try await read(path)
            })
        sheet = .removePerson(remove)
        Task { await remove.loadWebsites() }
        Task { await remove.loadAccounts(of: folderDetail.repository) }
    }

    func confirmRemovePerson() {
        guard case .removePerson(let remove) = sheet else { return }
        Task {
            guard await services.lock.ensureUnlocked() else { return }
            if await remove.confirm() {
                if case .removePerson = sheet { sheet = nil }
                await folderDetail?.load()
                await journal.refresh()
                health.markStale()
            }
        }
    }
}
