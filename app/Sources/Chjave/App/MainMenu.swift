import AppKit

/// The menu bar of Chjave, shown while one of its windows is open.
///
/// It is also where every `⌘` shortcut it lists is decided. AppKit offers
/// a `⌘` key to the menu bar before the window in front sees it, so the
/// rule is simple: what a menu lists, the menu runs, with the same actions
/// as the buttons. A window only gets the keys no menu lists, and the ones
/// whose menu item is greyed out right now (`⌘S` saves in a form, where
/// "Sync" is greyed out).
final class MainMenu: NSMenu {
    /// The window the key press being handled belongs to. Items are enabled
    /// for that window, not for whichever one macOS calls "key".
    private(set) weak var eventWindow: NSWindow?

    override func performKeyEquivalent(with event: NSEvent) -> Bool {
        // A key without ⌘ that one of our lines prints (↵ for "Copy
        // password") stays with the window: there it is also a line break
        // in the notes. AppKit would otherwise match it here.
        if event.type == .keyDown, !event.modifierFlags.contains(.command), let item = item(matching: event),
            item.target != nil
        {
            return false
        }
        guard event.type == .keyDown, event.modifierFlags.contains(.command), let item = item(matching: event),
            let menu = item.menu
        else {
            // Not one of ours to match: what macOS adds by itself (the
            // emoji picker, window tiling) keeps working.
            return super.performKeyEquivalent(with: event)
        }
        // A floating panel answers its own keys. Of the menu bar, only the
        // standard commands reach it: paste, quit…
        if event.window is FloatingPanel, item.target != nil { return false }
        eventWindow = event.window
        defer { eventWindow = nil }
        menu.update()
        // Greyed out: the window in front decides what the key means there.
        guard item.isEnabled else { return false }
        menu.performActionForItem(at: menu.index(of: item))
        return true
    }

    /// The item whose shortcut is this key press, in this menu or below.
    ///
    /// AppKit would look for it by itself, through the keyboard layout in
    /// use. Doing it here, with `shortcutCharacter`, gives the same answer
    /// on every layout: `⌘1` is the 1 key on a French keyboard too.
    func item(matching event: NSEvent) -> NSMenuItem? {
        let held = event.modifierFlags.intersection(Self.modifiers)
        let character: String? =
            switch event.specialKey {
            case .delete: "\u{8}"
            case .carriageReturn, .enter: "\r"
            default: event.shortcutCharacter
            }
        guard let character, !character.isEmpty else { return nil }
        return Self.find(in: self) { item in
            // A shortcut with the Globe key belongs to macOS.
            item.keyEquivalent == character && item.keyEquivalentModifierMask.intersection(Self.modifiers) == held
                && !item.keyEquivalentModifierMask.contains(.function)
        }
    }

    private static let modifiers: NSEvent.ModifierFlags = [.command, .shift, .option, .control]

    private static func find(in menu: NSMenu, where matches: (NSMenuItem) -> Bool) -> NSMenuItem? {
        for item in menu.items {
            if let submenu = item.submenu {
                if let found = find(in: submenu, where: matches) { return found }
            } else if !item.keyEquivalent.isEmpty, !item.isHidden, matches(item) {
                return item
            }
        }
        return nil
    }
}

/// What the menu bar can ask of the app itself.
enum AppCommand {
    case about, checkForUpdates, settings, help
}

/// Builds the menu bar and runs its commands.
///
/// The standard items (cut, paste, close, quit…) are sent to whoever has
/// the keyboard, the Mac way. Chjave's own items come back here, and from
/// here go to the main window's model or to the Settings window.
@MainActor
final class MainMenuController: NSObject, NSMenuItemValidation {
    private let manager: ManagerWindowController
    private let settings: SettingsWindowController
    private let updates: UpdateModel
    private let menu = MainMenu(title: "Chjave")

    init(manager: ManagerWindowController, settings: SettingsWindowController, updates: UpdateModel) {
        self.manager = manager
        self.settings = settings
        self.updates = updates
        super.init()
        build()
        NSApplication.shared.mainMenu = menu
    }

    /// True when the menu bar has a line for this key press. The Settings
    /// window asks before taking a combination as the global shortcut.
    func uses(_ event: NSEvent) -> Bool {
        menu.item(matching: event) != nil
    }

    // MARK: Building

    private func build() {
        let app = add(title: "Chjave")
        app.addItem(item(.menuBarAbout, .about))
        app.addItem(item(.menuBarCheckForUpdates, .checkForUpdates))
        app.addItem(.separator())
        app.addItem(item(.menuBarSettings, .settings, key: ","))
        app.addItem(.separator())
        let services = NSMenu(title: String(localized: .menuBarServices))
        app.addItem(withTitle: services.title, action: nil, keyEquivalent: "").submenu = services
        NSApplication.shared.servicesMenu = services
        app.addItem(.separator())
        app.addItem(standard(.menuBarHide, #selector(NSApplication.hide(_:)), key: "h"))
        app.addItem(standard(.menuBarHideOthers, #selector(NSApplication.hideOtherApplications(_:)), key: "h", [.command, .option]))
        app.addItem(standard(.menuBarShowAll, #selector(NSApplication.unhideAllApplications(_:))))
        app.addItem(.separator())
        app.addItem(standard(.menuQuit, #selector(NSApplication.terminate(_:)), key: "q"))

        let file = add(title: String(localized: .menuBarFile))
        file.addItem(item(.menuNew, .newEntry, key: "n"))
        file.addItem(item(.menuBarImport, .importFile, key: "i", [.command, .shift]))
        file.addItem(.separator())
        file.addItem(standard(.menuBarClose, #selector(NSWindow.performClose(_:)), key: "w"))

        let edit = add(title: String(localized: .menuBarEdit))
        edit.addItem(standard(.menuBarUndo, Selector(("undo:")), key: "z"))
        edit.addItem(standard(.menuBarRedo, Selector(("redo:")), key: "z", [.command, .shift]))
        edit.addItem(.separator())
        edit.addItem(standard(.menuBarCut, #selector(NSText.cut(_:)), key: "x"))
        edit.addItem(standard(.menuBarCopy, #selector(NSText.copy(_:)), key: "c"))
        edit.addItem(standard(.menuBarPaste, #selector(NSText.paste(_:)), key: "v"))
        edit.addItem(standard(.menuBarSelectAll, #selector(NSText.selectAll(_:)), key: "a"))
        edit.addItem(.separator())
        edit.addItem(item(.menuBarFilter, .filter, key: "f"))
        edit.addItem(.separator())
        edit.addItem(item(.menuBarEditEntry, .edit, key: "e"))
        edit.addItem(item(.menuBarAddFile, .addFile, key: "f", [.command, .shift]))
        edit.addItem(item(.favoritesAdd, .favorite, key: "d"))
        edit.addItem(item(.menuBarReveal, .reveal, key: "r"))
        edit.addItem(item(.menuBarHistory, .history, key: "y"))
        edit.addItem(item(.menuBarRestoreVersion, .restoreVersion, key: "r", [.command, .shift]))
        // ↵ is printed, not matched: without ⌘ a key goes to the window,
        // where it also has to stay a line break in the notes.
        edit.addItem(item(.menuBarCopyPassword, .copyPassword, key: "\r", []))
        edit.addItem(item(.menuBarCopyUsername, .copyUsername, key: "u"))
        edit.addItem(item(.menuBarCopyCode, .copyCode, key: "\r"))
        edit.addItem(item(.menuBarCopyExport, .copyExport, key: "e", [.command, .shift]))
        edit.addItem(item(.menuBarCopyReference, .copyReference, key: "c", [.command, .shift]))
        edit.addItem(item(.menuBarOpenAddress, .openAddress, key: "o"))
        edit.addItem(.separator())
        edit.addItem(item(.menuBarDelete, .delete, key: "\u{8}"))

        let view = add(title: String(localized: .menuBarView))
        view.addItem(item(.sidebarAll, .showAll, key: "1"))
        view.addItem(item(.sidebarDev, .showDev, key: "2"))
        view.addItem(item(.sidebarOtp, .showOtp, key: "3"))
        view.addItem(item(.sidebarRecents, .showRecents, key: "4"))
        view.addItem(item(.sidebarHealth, .showHealth, key: "5"))
        view.addItem(.separator())
        view.addItem(item(.menuBarSync, .showSync, key: "j"))

        let store = add(title: String(localized: .menuBarStore))
        store.addItem(item(.menuSync, .synchronize, key: "s"))
        store.addItem(item(.menuLock, .lock, key: "l"))
        store.addItem(.separator())
        store.addItem(item(.menuBarAddSpace, .addSpace, key: "e", [.command, .shift]))
        store.addItem(item(.menuBarAddPerson, .addPerson, key: "a", [.command, .shift]))
        store.addItem(item(.menuBarTidy, .tidy, key: "t", [.command, .shift]))
        store.addItem(.separator())
        store.addItem(item(.menuBarClearClipboard, .clearClipboard, key: "\u{8}", [.command, .shift]))

        let window = add(title: String(localized: .menuBarWindow))
        window.addItem(standard(.menuBarMinimize, #selector(NSWindow.performMiniaturize(_:)), key: "m"))
        window.addItem(standard(.menuBarZoom, #selector(NSWindow.performZoom(_:))))
        window.addItem(.separator())
        window.addItem(standard(.menuBarBringAllToFront, #selector(NSApplication.arrangeInFront(_:))))
        NSApplication.shared.windowsMenu = window

        let help = add(title: String(localized: .menuBarHelp))
        help.addItem(item(.menuBarHelpSource, .help))
        NSApplication.shared.helpMenu = help
    }

    private func add(title: String) -> NSMenu {
        let submenu = NSMenu(title: title)
        menu.addItem(withTitle: title, action: nil, keyEquivalent: "").submenu = submenu
        return submenu
    }

    /// A standard item: its action goes to whoever has the keyboard.
    private func standard(
        _ title: LocalizedStringResource, _ action: Selector, key: String = "",
        _ modifiers: NSEvent.ModifierFlags = .command
    ) -> NSMenuItem {
        let item = NSMenuItem(title: String(localized: title), action: action, keyEquivalent: key)
        item.keyEquivalentModifierMask = modifiers
        return item
    }

    /// One of Chjave's own items. What it does travels with it.
    private func item(
        _ title: LocalizedStringResource, _ command: ManagerCommand, key: String = "",
        _ modifiers: NSEvent.ModifierFlags = .command
    ) -> NSMenuItem {
        own(title, command, key: key, modifiers)
    }

    private func item(
        _ title: LocalizedStringResource, _ command: AppCommand, key: String = "",
        _ modifiers: NSEvent.ModifierFlags = .command
    ) -> NSMenuItem {
        own(title, command, key: key, modifiers)
    }

    private func own(
        _ title: LocalizedStringResource, _ command: Any, key: String, _ modifiers: NSEvent.ModifierFlags
    ) -> NSMenuItem {
        let item = standard(title, #selector(run(_:)), key: key, modifiers)
        // On a French keyboard, AppKit would turn `⌘1` into `⌘&`, in the menu
        // and for `item(matching:)`, which already reads the digit row.
        item.allowsAutomaticKeyEquivalentLocalization = false
        item.target = self
        item.representedObject = command
        return item
    }

    // MARK: Running

    @objc private func run(_ item: NSMenuItem) {
        switch item.representedObject {
        case let command as ManagerCommand: manager.run(command)
        case let command as AppCommand:
            switch command {
            case .about: settings.show(.about)
            case .checkForUpdates: updates.check()
            case .settings: settings.show()
            case .help: NSWorkspace.shared.open(SettingsWindowModel.sourceAddress)
            }
        default: break
        }
    }

    func validateMenuItem(_ item: NSMenuItem) -> Bool {
        if item.representedObject as? AppCommand == .checkForUpdates {
            item.isHidden = !updates.isWorking
            return updates.canCheck
        }
        guard let command = item.representedObject as? ManagerCommand else { return true }
        // The section in front carries a check mark; "Reveal" turns into
        // "Hide", "Add to Favorites" into "Remove".
        if let section = command.section {
            item.state = manager.section == section && manager.canRun(command, in: front) ? .on : .off
        }
        if command == .reveal {
            item.title = String(localized: manager.isRevealed ? .menuBarHidePassword : .menuBarReveal)
        }
        if command == .favorite {
            item.title = String(localized: manager.isFavorite ? .favoritesRemove : .favoritesAdd)
        }
        return manager.canRun(command, in: front)
    }

    /// The window the menu acts on: the one a key press came from, else
    /// the one with the keyboard.
    private var front: NSWindow? {
        menu.eventWindow ?? NSApplication.shared.keyWindow
    }
}
