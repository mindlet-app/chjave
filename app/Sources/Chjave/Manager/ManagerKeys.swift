import AppKit

/// A key press, reduced to what a shortcut is made of: one key, with or
/// without `⌘` and `⇧`.
struct KeyStroke: Equatable {
    enum Key: Equatable {
        case up, down, left, right, enter, escape, delete, tab
        /// A key by what it types, in lower case: `⌘S` is the S key on
        /// every keyboard layout.
        case character(String)
    }

    let key: Key
    var command = false
    var shift = false
    /// Only with `⇥`: `⌃⇥` switches between two kinds of things.
    var control = false

    static func command(_ character: String) -> KeyStroke {
        KeyStroke(key: .character(character), command: true)
    }

    /// Reads a key press. Nil for anything that cannot be a shortcut here.
    init?(_ event: NSEvent) {
        guard event.type == .keyDown else { return nil }
        let held = event.modifierFlags.intersection([.command, .option, .control, .shift])
        let isTab = event.specialKey == .tab || event.specialKey == .backTab
        guard held.isSubset(of: [.command, .shift]) || (isTab && held.isSubset(of: [.control, .shift])) else {
            return nil
        }
        command = held.contains(.command)
        shift = held.contains(.shift)
        control = held.contains(.control)
        switch event.specialKey {
        case .upArrow: key = .up
        case .downArrow: key = .down
        case .leftArrow: key = .left
        case .rightArrow: key = .right
        case .carriageReturn, .enter: key = .enter
        case .delete: key = .delete
        case .tab, .backTab: key = .tab
        default:
            // With ⌘ the digit row means its digit on every keyboard layout.
            let typed = command ? event.shortcutCharacter : event.charactersIgnoringModifiers?.lowercased()
            guard let characters = typed, !characters.isEmpty else { return nil }
            key = characters == "\u{1b}" ? .escape : .character(characters)
        }
    }

    init(key: Key, command: Bool = false, shift: Bool = false, control: Bool = false) {
        self.key = key
        self.command = command
        self.shift = shift
        self.control = control
    }
}

/// The keys of the main window that the menu bar does not list: arrows,
/// `↵`, `ESC`, and what a form or a sheet does with its own keys.
///
/// The window hands each key press to `handle` before any text field sees
/// it. Returning false lets the key through: that is how letters still
/// reach the field being typed in.
///
/// A shortcut has one path. What the menu bar lists (`⌘N`, `⌘1`, `⌘S`…)
/// is a `ManagerCommand`, run by the menu; it only reaches `handle` when
/// its menu item is disabled, and then it means something else here: `⌘S`
/// saves the form in front.
extension ManagerModel {
    func handle(_ stroke: KeyStroke) -> Bool {
        switch screen {
        case .loading: false
        case .setup: setup.handle(stroke)
        case .locked: handleLocked(stroke)
        case .main:
            switch sheet {
            case .new(let new): handleNew(stroke, new)
            case .delete: handleDelete(stroke)
            case .restore: handleRestore(stroke)
            case .conflict(let conflict): handleConflict(stroke, conflict)
            case .imported(let done): handleImported(stroke, done)
            case .addPerson(let add): handleAddPerson(stroke, add)
            case .removePerson(let remove): handleRemovePerson(stroke, remove)
            case .moveFolder: handleMoveFolder(stroke)
            case .tidy(let tidy): handleTidy(stroke, tidy)
            case .addSpace(let add): handleAddSpace(stroke, add)
            case .invite(let invite): handleInvite(stroke, invite)
            case .leaveSpace(let leave): handleLeaveSpace(stroke, leave)
            case .file(let file): handleFileSheet(stroke, file)
            case nil:
                if let importing { handleImport(stroke, importing) } else if form != nil { handleForm(stroke) } else { handleMain(stroke) }
            }
        }
    }

    private func handleLocked(_ stroke: KeyStroke) -> Bool {
        guard stroke == KeyStroke(key: .enter) else { return false }
        unlock()
        return true
    }

    /// The keys of the three columns, and of the sync view.
    private func handleMain(_ stroke: KeyStroke) -> Bool {
        if history != nil { return handleHistory(stroke) }
        switch section {
        case .sync: return handleJournal(stroke)
        case .health: return handleHealth(stroke)
        default: return handleBrowse(stroke)
        }
    }

    private func handleHealth(_ stroke: KeyStroke) -> Bool {
        switch stroke {
        case KeyStroke(key: .up): health.moveSelection(by: -1)
        case KeyStroke(key: .down): health.moveSelection(by: 1)
        case KeyStroke(key: .enter): health.selectedPoint.map(act(on:))
        case .command("r"): Task { await health.analyze() }
        default: return false
        }
        return true
    }

    private func handleHistory(_ stroke: KeyStroke) -> Bool {
        switch stroke {
        case KeyStroke(key: .up): history?.moveSelection(by: -1)
        case KeyStroke(key: .down): history?.moveSelection(by: 1)
        case KeyStroke(key: .escape): closeHistory()
        case KeyStroke(key: .character("c"), command: true, shift: true): copyCommitId()
        default: return false
        }
        return true
    }

    /// `↵` alone is swallowed: what comes back is chosen, not typed by reflex.
    private func handleRestore(_ stroke: KeyStroke) -> Bool {
        switch stroke {
        case KeyStroke(key: .escape): closeSheet()
        case KeyStroke(key: .enter, command: true): confirmRestore()
        case KeyStroke(key: .enter): break
        default: return false
        }
        return true
    }

    /// `↵` alone is swallowed: the choice is sent with `⌘↵`.
    private func handleConflict(_ stroke: KeyStroke, _ conflict: ConflictModel) -> Bool {
        switch stroke {
        case KeyStroke(key: .escape): closeSheet()
        case KeyStroke(key: .enter, command: true): confirmSettle()
        case KeyStroke(key: .enter): break
        case KeyStroke(key: .up): conflict.moveFocus(by: -1)
        case KeyStroke(key: .down), KeyStroke(key: .tab): conflict.moveFocus(by: 1)
        case KeyStroke(key: .tab, shift: true): conflict.moveFocus(by: -1)
        case KeyStroke(key: .left): conflict.chooseOnFocus(.mine)
        case KeyStroke(key: .right): conflict.chooseOnFocus(.theirs)
        case .command("r"): conflict.toggleReveal()
        default: return false
        }
        return true
    }

    /// The lines of an export: tick, file, write.
    private func handleImport(_ stroke: KeyStroke, _ importing: ImportModel) -> Bool {
        switch stroke {
        case KeyStroke(key: .up): importing.moveSelection(by: -1)
        case KeyStroke(key: .down): importing.moveSelection(by: 1)
        case KeyStroke(key: .character(" ")): importing.toggle()
        case KeyStroke(key: .escape): cancelImport()
        case KeyStroke(key: .enter, command: true): confirmImport()
        case KeyStroke(key: .enter): break
        case .command("o"): chooseImportFile()
        case .command("1"), .command("2"), .command("3"), .command("4"):
            guard case .character(let digit) = stroke.key, let number = Int(digit) else { return false }
            importing.fileSelected(inFolderNumber: number)
        default: return false
        }
        return true
    }

    /// `↵` erases the file in clear: the one thing left to do.
    private func handleImported(_ stroke: KeyStroke, _ done: ImportDone) -> Bool {
        switch stroke {
        case KeyStroke(key: .escape): closeSheet()
        case KeyStroke(key: .enter): if done.isDeleted { closeSheet() } else { done.deleteFile() }
        case KeyStroke(key: .character("f"), command: true, shift: true): done.showFile()
        default: return false
        }
        return true
    }

    /// The three steps to add someone. The fingerprint is confirmed with
    /// `⌘↵` only once the box is ticked: `↵` alone does nothing.
    private func handleAddPerson(_ stroke: KeyStroke, _ add: AddPersonModel) -> Bool {
        switch stroke {
        case KeyStroke(key: .escape): if add.step != .working { closeSheet() }
        case KeyStroke(key: .enter): break
        case .command("o") where add.step == .key: chooseKeyFile()
        case .command("v") where add.step == .key: add.readClipboard()
        case KeyStroke(key: .character(" ")) where add.step == .fingerprint: add.hasRead.toggle()
        case .command("c") where add.step == .fingerprint:
            if let key = add.key {
                NSPasteboard.general.clearContents()
                NSPasteboard.general.setString(key.fingerprint, forType: .string)
            }
        case KeyStroke(key: .enter, command: true): confirmAddPerson()
        default: return false
        }
        return true
    }

    /// Same rule as deleting: `⌘⌫` confirms, `↵` does nothing.
    /// `↵` asks, then moves; `⌫` skips; `↑↓` go from move to move.
    private func handleTidy(_ stroke: KeyStroke, _ tidy: TidyModel) -> Bool {
        switch stroke {
        case KeyStroke(key: .escape): closeTidy()
        case KeyStroke(key: .enter):
            switch tidy.step {
            case .consent, .failed: askTidyPlan()
            case .asking: break
            case .plan: if tidy.isFinished { closeTidy() } else { acceptMove() }
            }
        case KeyStroke(key: .delete): skipMove()
        case KeyStroke(key: .up): tidy.moveFocus(by: -1)
        case KeyStroke(key: .down): tidy.moveFocus(by: 1)
        default: return false
        }
        return true
    }

    private func handleRemovePerson(_ stroke: KeyStroke, _ remove: RemovePersonModel) -> Bool {
        switch stroke {
        case KeyStroke(key: .escape): if !remove.isWorking { closeSheet() }
        case KeyStroke(key: .enter): break
        case KeyStroke(key: .delete, command: true): confirmRemovePerson()
        // Two columns: ↑↓ change row, ←→ change column.
        case KeyStroke(key: .up): remove.moveFocus(by: -2)
        case KeyStroke(key: .down): remove.moveFocus(by: 2)
        case KeyStroke(key: .left): remove.moveFocus(by: -1)
        case KeyStroke(key: .right): remove.moveFocus(by: 1)
        case KeyStroke(key: .character(" ")): remove.toggleFocused()
        default: return false
        }
        return true
    }

    /// Where a folder goes: `⇥` takes the folder offered first.
    private func handleMoveFolder(_ stroke: KeyStroke) -> Bool {
        guard case .moveFolder(let move) = sheet else { return false }
        switch stroke {
        case KeyStroke(key: .escape): if !move.isWorking { closeSheet() }
        case KeyStroke(key: .enter), KeyStroke(key: .enter, command: true): confirmMoveFolder()
        case KeyStroke(key: .tab): if let first = move.completions.first { move.complete(with: first) }
        default: return false
        }
        return true
    }

    private func handleAddSpace(_ stroke: KeyStroke, _ add: AddSpaceModel) -> Bool {
        switch stroke {
        case KeyStroke(key: .escape): if !add.isWorking { closeSheet() }
        // A space is made on purpose: `↵` alone does nothing.
        case KeyStroke(key: .enter): break
        case KeyStroke(key: .enter, command: true): confirmAddSpace()
        default: return false
        }
        return true
    }

    private func handleInvite(_ stroke: KeyStroke, _ invite: InviteModel) -> Bool {
        switch stroke {
        case KeyStroke(key: .escape): if !invite.isWorking { closeSheet() }
        case KeyStroke(key: .enter), KeyStroke(key: .enter, command: true): confirmInvite()
        default: return false
        }
        return true
    }

    private func handleLeaveSpace(_ stroke: KeyStroke, _ leave: LeaveSpaceModel) -> Bool {
        switch stroke {
        case KeyStroke(key: .escape): if !leave.isWorking { closeSheet() }
        case KeyStroke(key: .enter): break
        case KeyStroke(key: .delete, command: true): confirmLeaveSpace()
        default: return false
        }
        return true
    }

    /// A folder shown for itself: what it holds, and its people.
    private func handleFolder(_ stroke: KeyStroke, _ folder: FolderModel) -> Bool {
        switch stroke {
        case KeyStroke(key: .up): folder.moveSelection(by: -1)
        case KeyStroke(key: .down): folder.moveSelection(by: 1)
        case KeyStroke(key: .enter): open(folder.selectedLine)
        // To the entries of the folder.
        case KeyStroke(key: .tab): moveSelection(by: 1)
        case KeyStroke(key: .delete, command: true): askRemovePerson()
        case .command("e"): openMoveFolder()
        default: return false
        }
        return true
    }

    private func handleBrowse(_ stroke: KeyStroke) -> Bool {
        if let folderDetail, !isFiltering, filter.isEmpty, handleFolder(stroke, folderDetail) { return true }
        if handleFiles(stroke) { return true }
        // In a folder, ←→ walk the tree of the sidebar. In the filter they
        // move the caret.
        if case .folder = section, !isFiltering {
            if stroke == KeyStroke(key: .right) { stepIntoFolder(); return true }
            if stroke == KeyStroke(key: .left) { stepOutOfFolder(); return true }
        }
        switch stroke {
        case KeyStroke(key: .up): moveSelection(by: -1)
        case KeyStroke(key: .down): moveSelection(by: 1)
        case KeyStroke(key: .enter): copyPassword()
        case KeyStroke(key: .escape):
            // A list the health asked for: back to the health.
            if case .found = section, !isFiltering, filter.isEmpty {
                section = .health
                return true
            }
            // An entry of a folder: back to the folder itself.
            if case .folder = section, !isFiltering, filter.isEmpty {
                showFolder()
                return true
            }
            guard isFiltering || !filter.isEmpty else { return false }
            filter = ""
            isFiltering = false
        default: return false
        }
        return true
    }

    private func handleJournal(_ stroke: KeyStroke) -> Bool {
        switch stroke {
        case KeyStroke(key: .up): journal.moveSelection(by: -1)
        case KeyStroke(key: .down): journal.moveSelection(by: 1)
        case KeyStroke(key: .enter): openJournalSelection()
        default: return false
        }
        return true
    }

    /// While an entry is edited. `↵` is left alone: it goes to the next line
    /// in the notes.
    private func handleForm(_ stroke: KeyStroke) -> Bool {
        switch stroke {
        case KeyStroke(key: .escape): cancelEdit()
        case KeyStroke(key: .enter, command: true), .command("s"): save()
        case .command("g"): form?.generate(with: services.generator)
        case .command("r"): form?.isRevealed.toggle()
        case .command("-"): services.generator.changeLength(by: -1)
        case .command("+"), .command("="), KeyStroke(key: .character("+"), command: true, shift: true):
            services.generator.changeLength(by: 1)
        default: return false
        }
        return true
    }

    private func handleNew(_ stroke: KeyStroke, _ new: NewEntryModel) -> Bool {
        switch stroke {
        case KeyStroke(key: .escape): closeSheet()
        case KeyStroke(key: .enter, command: true), .command("s"): create()
        // In the description, `↵` asks the assistant.
        case KeyStroke(key: .enter) where new.focus == .describe: suggest()
        // An account or a secret for developers.
        case KeyStroke(key: .tab, control: true), KeyStroke(key: .tab, shift: true, control: true): new.toggleKind()
        // In the name, `⇥` takes the folder offered first, if any.
        case KeyStroke(key: .tab) where new.focus == .path && !new.completions.isEmpty:
            new.complete(with: new.completions[0])
        // macOS would walk the fields by position: the sheet has its own order.
        case KeyStroke(key: .tab): new.moveFocus(by: 1)
        case KeyStroke(key: .tab, shift: true): new.moveFocus(by: -1)
        case .command("g"): new.password.generate(with: services.generator)
        case .command("r"): new.password.isRevealed.toggle()
        case .command("-"): services.generator.changeLength(by: -1)
        // On most layouts + is ⇧=: both are the same key.
        case .command("+"), .command("="), KeyStroke(key: .character("+"), command: true, shift: true):
            services.generator.changeLength(by: 1)
        default: return false
        }
        return true
    }

    /// `↵` is swallowed on purpose: nothing is ever deleted by reflex.
    private func handleDelete(_ stroke: KeyStroke) -> Bool {
        switch stroke {
        case KeyStroke(key: .escape): closeSheet()
        case KeyStroke(key: .delete, command: true): confirmDelete()
        case KeyStroke(key: .enter): break
        default: return false
        }
        return true
    }
}

/// What the menu bar can ask of the main window. Each one is a line of a
/// menu, with its shortcut: see `MainMenu`.
enum ManagerCommand: CaseIterable {
    // These work from any window, and with none open.
    case newEntry, importFile, synchronize, lock, clearClipboard
    // The sections of the sidebar.
    case showAll, showDev, showOtp, showRecents, showHealth, showSync
    // The list, and the selected entry.
    case addPerson, tidy, addSpace
    case filter, edit, addFile, favorite, reveal, history, restoreVersion, copyPassword, copyUsername, copyCode, copyExport, copyReference, openAddress, delete

    /// False for what only makes sense with the main window in front.
    var worksFromAnywhere: Bool {
        switch self {
        case .newEntry, .importFile, .synchronize, .lock, .clearClipboard: true
        default: false
        }
    }

    var section: ManagerModel.Section? {
        switch self {
        case .showAll: .all
        case .showDev: .dev
        case .showOtp: .otp
        case .showRecents: .recents
        case .showHealth: .health
        case .showSync: .sync
        default: nil
        }
    }
}

extension ManagerModel {
    /// Whether `command` can run right now. The menu bar greys out the rest,
    /// and a greyed shortcut is left to `handle`.
    func canRun(_ command: ManagerCommand) -> Bool {
        // A form or a sheet in front keeps the keyboard for itself.
        guard sheet == nil, form == nil else { return false }
        // An export on screen: its keys first. Only the lock still works, and it drops it.
        if importing != nil, screen == .main { return command == .lock && services.lock.canLock }
        let isBrowsing = screen == .main && section != .sync && section != .health && history == nil
        // The versions of an entry: only what makes sense for an old version.
        if let history, screen == .main {
            switch command {
            case .reveal, .copyPassword: return history.selectedSecret != nil
            case .restoreVersion: return !history.isCurrent && history.selectedSecret != nil && !history.differences.isEmpty
            case .newEntry, .importFile, .synchronize, .lock, .clearClipboard, .showAll, .showDev, .showOtp, .showRecents, .showHealth, .showSync:
                break
            default: return false
            }
        }
        switch command {
        // Locked, or still reading the store: the sheet opens once the entries are on screen.
        case .newEntry: return screen != .setup
        case .importFile: return screen == .main
        case .addPerson: return isBrowsing && canShare
        case .addSpace: return screen == .main
        case .tidy: return canTidy
        case .synchronize: return vault.syncBadge != .localOnly && vault.syncBadge != .syncing
        case .lock: return services.lock.canLock
        case .clearClipboard: return services.clipboard.holdsSecret
        case .showAll, .showDev, .showOtp, .showRecents, .showHealth, .showSync: return screen == .main
        case .filter: return isBrowsing
        // On a file, ⌘E and ⌘⌫ are for the file.
        case .edit: return isBrowsing && detail.secret != nil && activeFile == nil
        case .reveal: return isBrowsing && detail.secret != nil
        case .addFile: return isBrowsing && canAddFiles
        case .history: return isBrowsing && canOpenHistory
        case .restoreVersion: return false
        case .copyPassword, .favorite: return isBrowsing && selectedEntry != nil
        case .copyUsername:
            // Unknown until the entry is decrypted: then it is tried.
            guard isBrowsing, selectedEntry != nil else { return false }
            return detail.secret.map { $0.username?.nonBlank != nil } ?? true
        case .copyCode: return isBrowsing && selectedEntry.map { $0.hasOtp != false } ?? false
        // The variable is only known once the entry is decrypted.
        case .copyExport, .copyReference: return isBrowsing && detail.secret?.env?.nonBlank != nil
        case .openAddress: return isBrowsing && (detail.secret?.url?.nonBlank != nil || folderSite != nil)
        // In the filter field, ⌘⌫ erases what was typed, as everywhere.
        case .delete: return isBrowsing && selectedEntry != nil && !isFiltering && activeFile == nil
        }
    }

    func run(_ command: ManagerCommand) {
        guard canRun(command) else { return }
        switch command {
        case .newEntry: newEntryWhenReady(named: "")
        case .importFile: chooseImportFile()
        case .addPerson: openAddPerson()
        case .addSpace: openAddSpace(.share)
        case .tidy: openTidy()
        case .synchronize: synchronize()
        case .lock: lock()
        case .clearClipboard: clearClipboard()
        case .showAll, .showDev, .showOtp, .showRecents, .showHealth, .showSync: command.section.map { section = $0 }
        case .filter: isFiltering = true
        case .edit: beginEdit()
        case .addFile: chooseFiles()
        case .favorite: toggleFavorite()
        case .reveal: if let history { history.toggleReveal() } else { detail.toggleReveal() }
        case .history: openHistory()
        case .restoreVersion: askRestore()
        case .copyPassword: if history != nil { copyVersionPassword() } else { copyPassword() }
        case .copyUsername: copyUsername()
        case .copyCode: copyCode()
        case .copyExport: copyExport()
        case .copyReference: copyReference()
        case .openAddress: if let folderSite { openSite(of: folderSite) } else { openAddress() }
        case .delete: askDelete()
        }
    }
}
