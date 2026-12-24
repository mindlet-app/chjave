import AppKit
import ChjaveCore

/// What the person can do in the main window. Every button and every key
/// ends up in one of these.
extension ManagerModel {
    // MARK: Copying

    func copyPassword() {
        copy { secret, entry in
            self.services.clipboard.copySecret(
                secret.password, kind: .password, entryPath: entry.path,
                lifetime: self.services.settings.clipboardLifetime)
        }
    }

    /// Copies the two-factor code. It leaves the clipboard when it stops
    /// being valid.
    func copyCode() {
        copy { secret, entry in
            guard let uri = secret.otpUri?.nonBlank else { throw VaultError.NoOtp }
            let code = try otpCode(uri: uri, unixSeconds: UInt64(Date.now.timeIntervalSince1970))
            self.services.clipboard.copySecret(
                code.code, kind: .otp, entryPath: entry.path, lifetime: TimeInterval(code.remaining))
        }
    }

    /// A username is not a secret: it is copied in clear and stays.
    func copyUsername() {
        copy { secret, entry in
            guard let username = secret.username?.nonBlank else { return }
            self.services.clipboard.copyPlain(username, kind: .username, entryPath: entry.path)
        }
    }

    /// Copies `export NAME='value'`, ready for a terminal. It holds the
    /// secret: it leaves the clipboard like a password.
    func copyExport() {
        copy { secret, entry in
            guard let name = secret.env?.nonBlank else { return }
            self.services.clipboard.copySecret(
                exportLine(name: name, value: secret.password), kind: .export, entryPath: entry.path,
                lifetime: self.services.settings.clipboardLifetime)
        }
    }

    /// Copies the line that names the entry in a project's `.env.chjave`.
    /// A name and a path: copied in clear, and it stays.
    func copyReference() {
        copy { secret, entry in
            guard let name = secret.env?.nonBlank else { return }
            let line = Formats.reference(variable: name, path: entry.path)
            self.services.clipboard.copyPlain(line, kind: .reference, entryPath: entry.path)
        }
    }

    /// Opens the address of the entry in the browser.
    func openAddress() {
        if let address = detail.secret?.url?.nonBlank { open(address: address) }
    }

    func open(address: String) {
        // "github.com" is how people write it; a browser wants a scheme.
        let text = address.contains("://") ? address : "https://" + address
        if let url = URL(string: text) { NSWorkspace.shared.open(url) }
    }

    func clearClipboard() {
        services.clipboard.clearIfOurs()
    }

    private func copy(_ write: @escaping @MainActor (SecretData, Entry) throws -> Void) {
        guard let entry = selectedEntry else { return }
        Task {
            do {
                // The detail usually holds it already; if not, decrypt now.
                let isShown = detail.entry?.path == entry.path
                let secret = if isShown, let shown = detail.secret { shown } else { try await read(entry.path) }
                try write(secret, entry)
                await vault.markUsed(entry.path)
            } catch is Locked {
            } catch {
                detail.fail(Failure(error), for: entry)
            }
        }
    }

    // MARK: Editing

    func beginEdit() {
        guard let entry = detail.entry, let secret = detail.secret, sheet == nil else { return }
        detail.hide()
        form = EntryFormModel(
            entry: entry, secret: secret, versionCount: detail.versions.count,
            isSent: vault.syncStatus?.upstream != nil)
    }

    func cancelEdit() {
        form = nil
    }

    func save() {
        guard let form, !form.isSaving, form.canSave else { return }
        form.isSaving = true
        Task {
            do {
                // The content first: if the move then fails, nothing typed is lost.
                let moved = form.pathChanged ? form.trimmedPath : nil
                try await vault.update(form.entry.path, form.secret, movingTo: moved)
                if let path = moved {
                    self.form = nil
                    entriesChanged()
                    // Moved out of what the list shows: show everything.
                    if !entryRows.contains(where: { $0.path == path }) {
                        section = .all
                        filter = ""
                    }
                    select(path)
                } else {
                    self.form = nil
                }
                detail.reload()
            } catch {
                form.failure = Failure(error)
                form.isSaving = false
            }
        }
    }

    // MARK: Two-factor codes

    /// Reads the QR code on the clipboard into the entry being edited or
    /// created. Says so when the clipboard holds no picture.
    func pasteQr() {
        let image = TwoFactor.clipboardImage()
        if let form {
            Task { await form.readQr(image) }
        } else if case .new(let new) = sheet, new.kind == .account {
            new.focus = .otp
            Task { await new.readQr(image) }
        }
    }

    /// `⌘V` with a picture on the clipboard, in a form that has a
    /// two-factor field: nothing else there takes a picture. A copied text
    /// is left to the field that has the keyboard.
    func pasteQrKey(_ event: NSEvent) -> Bool {
        guard event.type == .keyDown,
            event.modifierFlags.intersection(.deviceIndependentFlagsMask) == .command,
            event.charactersIgnoringModifiers?.lowercased() == "v"
        else { return false }
        let hasField: Bool =
            if form != nil {
                true
            } else if case .new(let new) = sheet {
                new.kind == .account
            } else {
                false
            }
        guard hasField, TwoFactor.clipboardImage() != nil else { return false }
        pasteQr()
        return true
    }

    // MARK: Creating

    /// Opens the sheet for a new entry: in the folder being looked at, a
    /// secret for developers from their section. Elsewhere the name starts
    /// empty, and the folders are offered as it is typed.
    /// `name` starts the name field: what was typed in the search panel.
    func newEntry(named name: String = "") {
        guard screen == .main, sheet == nil else { return }
        form = nil
        var folder = ""
        if case .folder(let current) = section { folder = current }
        let devFolders = Set(vault.entries.filter(\.isDevSecret).map(\.folder)).filter { !$0.isEmpty }
        let new = NewEntryModel(
            folders: vault.folders, folder: folder,
            devFolders: devFolders.sorted { $0.localizedStandardCompare($1) == .orderedAscending },
            recentFolder: lastCreatedFolder, canDescribe: services.assistant.isReady,
            kind: section == .dev ? .dev : .account)
        // A name with its own folder ("perso/figma") is taken as typed.
        if !name.isEmpty {
            new.path = name.contains("/") ? name : new.path + name
            new.focus = .path
        }
        sheet = .new(new)
    }

    /// Asks the assistant where the account described goes, and fills the
    /// sheet with its answer. Nothing is created: the person checks first.
    func suggest() {
        guard case .new(let new) = sheet, new.canSuggest, let description = new.description.nonBlank else { return }
        let assistant = services.assistant
        new.startSuggesting()
        Task {
            do {
                new.apply(try await assistant.suggest(description, entries: vault.entries.map(\.path)))
            } catch {
                new.failSuggesting(Failure(assistant: error, provider: assistant.provider.name))
            }
        }
    }

    func create() {
        guard case .new(let new) = sheet, !new.isSaving, new.canCreate else { return }
        new.isSaving = true
        Task {
            do {
                let path = new.trimmedPath
                try await vault.add(path, new.secret)
                sheet = nil
                lastCreatedFolder = new.folder
                // Show the new entry where it landed: in the same list when
                // it belongs there, so that the next one is made from it too.
                let staysHere =
                    switch section {
                    case .all: true
                    case .dev: new.kind == .dev
                    case .folder(let folder): FolderTree.contains(folder, new.folder)
                    default: false
                    }
                if !staysHere { section = .all }
                filter = ""
                select(path)
            } catch {
                new.failure = Failure(error)
                new.isSaving = false
            }
        }
    }

    /// Who would be able to read the entry being created. Only its folder
    /// decides, so any name in that folder gives the answer.
    func loadReaders(for new: NewEntryModel) async {
        new.readers = await vault.readers(of: new.folder.isEmpty ? "x" : new.folder + "/x")
    }

    // MARK: Deleting

    func askDelete() {
        guard let entry = selectedEntry, sheet == nil, form == nil else { return }
        sheet = .delete(entry)
    }

    func confirmDelete() {
        guard case .delete(let entry) = sheet else { return }
        Task {
            do {
                // The line below takes the place of the one that goes.
                let entries = entryRows
                let index = entries.firstIndex { $0.path == entry.path } ?? 0
                let next = entries.indices.contains(index + 1) ? entries[index + 1] : entries[..<index].last
                try await vault.remove(entry.path)
                sheet = nil
                select(next?.path)
            } catch {
                sheet = nil
                detail.fail(Failure(error), for: entry)
            }
        }
    }

    func closeSheet() {
        // A plan being asked for, or a move being made, decides itself.
        if case .tidy = sheet { return closeTidy() }
        sheet = nil
    }

    // MARK: History

    /// Whether the selected entry has a history to open: the store must be
    /// a Git repository.
    var canOpenHistory: Bool {
        selectedEntry != nil && history == nil && form == nil && sheet == nil
            && vault.syncStatus?.isRepository == true
    }

    /// Opens the versions of the selected entry.
    func openHistory() {
        guard canOpenHistory, let entry = selectedEntry else { return }
        let history = HistoryModel(
            entry: entry, current: detail.entry?.path == entry.path ? detail.secret : nil, vault: vault,
            settings: services.settings,
            readCurrent: { [weak self] path in
                guard let self else { throw Locked() }
                return try await read(path)
            },
            readVersion: { [weak self] version in
                guard let self, await services.lock.ensureUnlocked() else { throw Locked() }
                return try await vault.read(version)
            })
        detail.hide()
        self.history = history
        Task { await history.load() }
    }

    func closeHistory() {
        history?.hide()
        history = nil
    }

    func askRestore() {
        guard let history, sheet == nil, !history.isCurrent, history.selectedSecret != nil,
            !history.differences.isEmpty
        else { return }
        history.prepareRestore()
        sheet = .restore(history)
    }

    func confirmRestore() {
        guard case .restore(let history) = sheet else { return }
        Task {
            if await history.restore() {
                sheet = nil
                detail.reload()
            }
        }
    }

    /// Copies the password of the version looked at. It leaves the
    /// clipboard like any password.
    func copyVersionPassword() {
        guard let history, let secret = history.selectedSecret, !secret.password.isEmpty else { return }
        services.clipboard.copySecret(
            secret.password, kind: .password, entryPath: history.entry.path,
            lifetime: services.settings.clipboardLifetime)
    }

    /// The id of a commit is not a secret: copied in clear.
    func copyCommitId() {
        guard let history, let version = history.selected else { return }
        services.clipboard.copyPlain(
            String(version.commit.id.prefix(7)), kind: .commit, entryPath: history.entry.path)
    }

    // MARK: Health

    /// Does what a point of the health says.
    func act(on point: HealthModel.Point) {
        switch point.action {
        case .backupKey: openSettings(.keys)
        case .sync: synchronize()
        case .settleConflict: openConflict()
        case .show(let title, let paths): section = .found(Found(title: title, paths: paths))
        case .showDev: section = .dev
        case nil: break
        }
    }

    // MARK: Conflict

    /// Opens the choice between the two versions of what both sides
    /// changed.
    func openConflict() {
        guard screen == .main, form == nil else { return }
        if case .conflict = sheet { return }
        let conflict = ConflictModel(
            vault: vault, settings: services.settings,
            readVersion: { [weak self] version in
                guard let self, await services.lock.ensureUnlocked() else { throw Locked() }
                return try await vault.read(version)
            })
        sheet = .conflict(conflict)
        Task {
            await conflict.load()
            // Locked while reading: nothing to choose on.
            if conflict.items.isEmpty, conflict.failure == nil, services.lock.isLocked { closeSheet() }
        }
    }

    func confirmSettle() {
        guard case .conflict(let conflict) = sheet else { return }
        Task {
            if await conflict.save() {
                if case .conflict = sheet { sheet = nil }
                detail.reload()
                await journal.refresh()
            }
        }
    }

    // MARK: Sync and lock

    func synchronize() {
        // Stopped on a conflict: syncing again would stop the same way.
        if vault.syncBadge == .conflict {
            openConflict()
            return
        }
        Task {
            await vault.synchronize()
            await journal.refresh()
        }
    }

    func lock() {
        services.lock.lock()
    }

    /// Shows the entry a line of the journal talks about, if it still exists.
    func openJournalSelection() {
        if let path = journal.deleted { return undelete(path) }
        if let file = journal.deletedFile { return undeleteFile(file.name, of: file.path) }
        guard let change = journal.selectedLine?.change, ![.imported, .shared, .unshared].contains(change.kind),
            vault.entries.contains(where: { $0.path == change.path })
        else {
            return
        }
        section = .all
        select(change.path)
    }

    /// Puts back what the selected line says was deleted, and shows it.
    private func undelete(_ path: String) {
        guard !journal.isRestoring else { return }
        Task {
            guard let back = await journal.undelete(path), let first = back.first else { return }
            if first == path {
                section = .all
                select(path)
            } else {
                section = .folder(path)
            }
        }
    }
}
