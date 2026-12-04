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

    static func command(_ character: String) -> KeyStroke {
        KeyStroke(key: .character(character), command: true)
    }

    /// Reads a key press. Nil for anything that cannot be a shortcut here.
    init?(_ event: NSEvent) {
        guard event.type == .keyDown else { return nil }
        let held = event.modifierFlags.intersection([.command, .option, .control, .shift])
        guard held.isSubset(of: [.command, .shift]) else { return nil }
        command = held.contains(.command)
        shift = held.contains(.shift)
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

    init(key: Key, command: Bool = false, shift: Bool = false) {
        self.key = key
        self.command = command
        self.shift = shift
    }
}

/// Every shortcut of the main window, in one place.
///
/// The window hands each key press to `handle` before any text field sees
/// it. Returning false lets the key through: that is how letters still
/// reach the field being typed in.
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
            case nil: form != nil ? handleForm(stroke) : handleMain(stroke)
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
        switch stroke {
        case .command("n"): newEntry()
        case .command("1"): section = .all
        case .command("3"): section = .otp
        case .command("4"): section = .recents
        case .command("j"): section = .sync
        case .command("s"): synchronize()
        case .command("l"): lock()
        case KeyStroke(key: .delete, command: true, shift: true): clearClipboard()
        default: return section == .sync ? handleJournal(stroke) : handleBrowse(stroke)
        }
        return true
    }

    private func handleBrowse(_ stroke: KeyStroke) -> Bool {
        switch stroke {
        case KeyStroke(key: .up): moveSelection(by: -1)
        case KeyStroke(key: .down): moveSelection(by: 1)
        case KeyStroke(key: .enter): copyPassword()
        case KeyStroke(key: .enter, command: true): copyCode()
        case .command("f"): isFiltering = true
        case .command("e"): beginEdit()
        case .command("r"): detail.toggleReveal()
        case .command("u"): copyUsername()
        case .command("o"): openAddress()
        case KeyStroke(key: .delete, command: true):
            // In the filter field, ⌘⌫ erases what was typed, as everywhere.
            if isFiltering { return false }
            askDelete()
        case KeyStroke(key: .escape):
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
        case .command("g"): form?.generate()
        case .command("r"): form?.isRevealed.toggle()
        default: return false
        }
        return true
    }

    private func handleNew(_ stroke: KeyStroke, _ new: NewEntryModel) -> Bool {
        switch stroke {
        case KeyStroke(key: .escape): closeSheet()
        case KeyStroke(key: .enter, command: true), .command("s"): create()
        // macOS would walk the fields by position, and reach the password
        // second: the sheet has its own order.
        case KeyStroke(key: .tab): new.moveFocus(by: 1)
        case KeyStroke(key: .tab, shift: true): new.moveFocus(by: -1)
        case .command("g"): new.generator.regenerate()
        case .command("-"): new.generator.changeLength(by: -1)
        // On most layouts + is ⇧=: both are the same key.
        case .command("+"), .command("="), KeyStroke(key: .character("+"), command: true, shift: true):
            new.generator.changeLength(by: 1)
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
