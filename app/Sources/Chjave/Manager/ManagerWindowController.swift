import AppKit
import ChjaveAssistant
import ChjaveCore
import ChjaveKit
import ChjaveNotices
import SwiftUI

/// The main window of Chjave: the place to manage entries.
///
/// It is a standard macOS window, with the system's title bar and corners.
/// While it is open Chjave shows in the Dock like any app; when it closes,
/// Chjave goes back to living in the menu bar.
@MainActor
final class ManagerWindowController: NSObject, NSWindowDelegate {
    private let services: Services
    private let model: ManagerModel
    private var window: KeyedWindow?

    init(services: Services) {
        self.services = services
        model = ManagerModel(services: services)
    }

    /// Shows the window. `newEntry` opens it on the form for a new entry,
    /// whose name starts with `name`.
    func show(newEntry: Bool = false, named name: String = "") {
        let window = window ?? makeWindow()
        // With a main window open Chjave is a regular app: Dock icon, ⌘Tab.
        Foreground.show(window)
        model.appear()
        if newEntry { model.newEntryWhenReady(named: name) }
    }

    /// Opens the settings on one section, from a button of the window.
    var openSettings: (SettingsWindowModel.Section) -> Void {
        get { model.openSettings }
        set { model.openSettings = newValue }
    }

    /// Shows the window on one section of the sidebar.
    func show(section: ManagerModel.Section) {
        show()
        model.section = section
        // The island announced a conflict: what to do about it comes first.
        if section == .sync, model.vault.syncBadge == .conflict { model.openConflict() }
    }

    /// Shows the window on one entry, or on a folder, from the menu bar or a notice: among
    /// the dev secrets if it is one, else in its folder.
    func show(entry path: String) {
        show()
        Task {
            // A notice can be what started the app: the store is not read yet.
            if !model.vault.isLoaded { await model.vault.reload() }
            guard let entry = model.vault.entry(at: path) else {
                if model.vault.holds(path) || model.vault.sharedSpaces.contains(path) { model.section = .folder(path) }
                return
            }
            model.section = entry.isDevSecret ? .dev : entry.folder.isEmpty ? .all : .folder(entry.folder)
            model.filter = ""
            model.select(path)
        }
    }

    /// What the first launch knows about the keys and their backup. The
    /// Settings window reads it too.
    var setup: SetupModel { model.setup }

    // MARK: The menu bar

    /// Whether the menu bar can run `command`, the keyboard being in
    /// `front`. Most commands need the main window there.
    func canRun(_ command: ManagerCommand, in front: NSWindow?) -> Bool {
        guard command.worksFromAnywhere || (front != nil && front === window) else { return false }
        return model.canRun(command)
    }

    func run(_ command: ManagerCommand) {
        // A new entry is created in the main window: it comes first.
        if command == .newEntry, model.canRun(command) {
            show(newEntry: true)
        } else if command == .importFile, model.canRun(command) {
            // The file is chosen over the window, which comes first.
            show()
            model.run(command)
        } else {
            model.run(command)
        }
    }

    /// The section of the sidebar in front, for its check mark in the menu.
    var section: ManagerModel.Section { model.section }
    /// True while the password of the selected entry shows in clear.
    var isRevealed: Bool { model.history?.reveal.isOn ?? model.detail.reveal.isOn }
    /// Whether the selected entry is a favorite: the menu then takes it off.
    var isFavorite: Bool { model.selectedEntry?.isFavorite == true }

    private func makeWindow() -> KeyedWindow {
        let window = KeyedWindow(
            contentRect: NSRect(x: 0, y: 0, width: 1180, height: 721),
            styleMask: [.titled, .closable, .miniaturizable, .resizable], backing: .buffered, defer: true)
        // A real title bar, in the colour of the sidebar under it.
        window.titlebarAppearsTransparent = true
        window.backgroundColor = NSColor(resource: .surface)
        window.isReleasedWhenClosed = false
        window.delegate = self
        window.onKey = { [model] stroke in model.handle(stroke) }
        // A picture of a QR code, pasted into a form.
        window.onRawKey = { [model] event in model.pasteQrKey(event) }
        window.contentView = NSHostingView(rootView: ManagerView(model: model))
        model.files.previewer.join(window)
        window.setContentSize(NSSize(width: 1180, height: 721))
        window.center()
        window.setFrameAutosaveName("manager")
        self.window = window
        followScreen()
        #if DEBUG
            registerForDebug(window)
        #endif
        return window
    }

    /// The title says where you are: the first launch has its own.
    private func followScreen() {
        follow(self) {
            $0.window?.title = $0.model.screen == .setup ? String(localized: .setupWindowTitle) : "Chjave"
        } change: { _ in }
    }

    // MARK: NSWindowDelegate

    func windowDidBecomeKey(_ notification: Notification) {
        // The footer of the window says what was copied: no second banner.
        services.clipboard.isShownInWindow = true
        model.keyChanged(true)
    }

    func windowDidResignKey(_ notification: Notification) {
        services.clipboard.isShownInWindow = false
        model.keyChanged(false)
    }

    func windowWillClose(_ notification: Notification) {
        services.clipboard.isShownInWindow = false
        model.keyChanged(false)
        model.files.closePreview()
        if let window { Foreground.closed(window) }
    }

    #if DEBUG
        /// Gives the debug driver the window, a few actions and what the
        /// model holds. Nothing secret is reported.
        private func registerForDebug(_ window: NSWindow) {
            let model = model
            DebugDriver.windows["manager"] = window
            FilesDebug.register(model)
            DebugDriver.commands["select"] = { model.select($0) }
            // The name field of the entry being edited: the driver cannot type "/" in it.
            DebugDriver.commands["form-path"] = { model.form?.path = $0 }
            // The sentence of the new entry, then the question: the driver cannot type spaces.
            DebugDriver.commands["describe"] = { text in
                guard case .new(let new) = model.sheet else { return }
                new.description = text
                model.suggest()
            }
            // A key for the assistant, kept apart under CHJAVE_DEFAULTS_SUITE; "-" removes it.
            DebugDriver.commands["assistant-key"] = { key in
                try? key == "-" ? model.services.assistant.forgetKey() : model.services.assistant.saveKey(key)
            }
            DebugDriver.commands["assistant-sharing"] = { name in
                if let sharing = Sharing(rawValue: name) { model.services.assistant.sharing = sharing }
            }
            DebugDriver.facts["assistant"] = {
                var facts: [String: Any] = ["ready": model.services.assistant.isReady]
                if case .new(let new) = model.sheet {
                    facts["path"] = new.path
                    facts["username"] = new.draft.username
                    facts["url"] = new.draft.url
                    facts["notes"] = new.draft.notes
                    facts["suggesting"] = new.isSuggesting
                    facts["similar"] = new.suggestion?.similar ?? []
                    facts["failure"] = new.suggestionFailure.map { String(localized: $0.title) } ?? ""
                    facts["focus"] = new.focus.map { "\($0)" } ?? ""
                    facts["kind"] = "\(new.kind)"
                    facts["env"] = new.draft.env
                }
                return facts
            }
            // A field of the new entry, by name: the driver cannot type "/", "_" or "-".
            DebugDriver.commands["new-field"] = { text in
                guard case .new(let new) = model.sheet, let equals = text.firstIndex(of: "=") else { return }
                let value = String(text[text.index(after: equals)...])
                switch text[..<equals] {
                case "path": new.path = value
                case "env": new.draft.env = value
                case "expires": new.draft.expires = value
                case "otp": new.draft.otp = value
                case "kind": new.kind = value == "dev" ? .dev : .account
                default: break
                }
            }
            DebugDriver.commands["create"] = { _ in model.create() }
            // "generator-recipe:open" unfolds the recipe under the password; "close" folds it.
            DebugDriver.commands["generator-recipe"] = { command in
                let form: EntryForm? = if case .new(let new) = model.sheet { new } else { model.form }
                form?.password.showsRecipe = command == "open"
            }
            // A picture of a QR code, as if dropped: the driver does not touch the clipboard.
            DebugDriver.commands["qr"] = { path in
                let image = TwoFactor.image(at: URL(fileURLWithPath: path))
                if let form = model.form {
                    Task { await form.readQr(image) }
                } else if case .new(let new) = model.sheet {
                    Task { await new.readQr(image) }
                }
            }
            DebugDriver.commands["form-otp"] = { model.form?.draft.otp = $0 }
            // Whether a code is set up, and its issuer: never the secret.
            DebugDriver.facts["otp"] = {
                func facts(_ address: String?, _ problem: LocalizedStringResource?) -> [String: Any] {
                    let code = OtpCode.from(address)
                    return [
                        "valid": code != nil, "issuer": code?.issuer ?? "",
                        "problem": problem.map { String(localized: $0) } ?? "",
                    ]
                }
                if let form = model.form {
                    return facts(form.otpAddress, form.qrProblem).merging(["editing": form.isEditingOtp]) { $1 }
                }
                if case .new(let new) = model.sheet { return facts(new.otpAddress, new.qrProblem) }
                return [:]
            }
            DebugDriver.facts["dev"] = {
                [
                    "due": model.dueCount,
                    "entries": model.vault.entries.filter(\.isDevSecret).map {
                        ["path": $0.path, "env": $0.env ?? "", "expires": $0.expires ?? ""]
                    },
                    "detailEnv": model.detail.secret?.env ?? "",
                ]
            }
            DebugDriver.commands["section"] = { name in
                switch name {
                case "all": model.section = .all
                case "otp": model.section = .otp
                case "dev": model.section = .dev
                case "recents": model.section = .recents
                case "sync": model.section = .sync
                case "health": model.section = .health
                default: model.section = .folder(name)
                }
            }
            // An export to import: the driver cannot use the open panel.
            DebugDriver.commands["import"] = { model.openImport(URL(fileURLWithPath: $0)) }
            DebugDriver.facts["import"] = {
                guard let importing = model.importing else { return ["open": false] }
                return [
                    "open": true, "format": "\(importing.preview.format)", "selection": importing.selection,
                    "lines": importing.lines.map { "\($0.isOn ? "x" : "-") \($0.path) \($0.state)" },
                    "failure": importing.failure.map { String(localized: $0.title) } ?? "",
                ]
            }
            // ⌘⇧A and ⌘⌫ on a person: the driver's keys do not reach the menu.
            DebugDriver.commands["share-add"] = { _ in model.openAddPerson() }
            DebugDriver.commands["share-remove"] = { _ in model.askRemovePerson() }
            // The sheets of a space: which one, then what is typed there.
            DebugDriver.commands["space"] = { name in
                switch name {
                case "share": model.openAddSpace(.share)
                case "join": model.openAddSpace(.join)
                case "invite": model.openInvite()
                case "leave": model.askLeaveSpace()
                case "confirm": model.confirmAddSpace()
                case "leave-confirm": model.confirmLeaveSpace()
                case "remove-last":
                    if let folder = model.folderDetail { folder.select(.person(folder.people.count - 1)) }
                    model.askRemovePerson()
                case "remove-confirm": model.confirmRemovePerson()
                case "notice": Task { await model.services.notices.set(.changes, on: true) }
                case "read":
                    if case .addPerson(let add) = model.sheet { add.hasRead = true }
                case "add": model.confirmAddPerson()
                case "check":
                    if let offer = model.folderDetail?.keys.flatMap({ $0.requests.first ?? $0.toCheck.first }) { model.check(offer) }
                default: break
                }
            }
            DebugDriver.commands["space-set"] = { text in
                let parts = text.split(separator: "=", maxSplits: 1).map(String.init)
                guard parts.count == 2, case .addSpace(let add) = model.sheet else { return }
                switch parts[0] {
                case "folder": add.folder = parts[1]
                case "name": add.nameFolder(parts[1])
                case "owner": add.owner = parts[1]
                case "repository": add.nameRepository(parts[1])
                case "login": add.login = parts[1]
                case "address":
                    add.place = .address
                    add.choose(nil)
                    add.address = parts[1]
                default: break
                }
            }
            DebugDriver.facts["spaces"] = {
                var facts: [String: Any] = [
                    "spaces": model.vault.spaces.map { "\($0.folder.isEmpty ? "/" : $0.folder) \(model.vault.badge(of: $0.folder))" },
                    "requests": model.folderDetail?.keys?.requests.map(\.key.userId) ?? [],
                    "toCheck": model.folderDetail?.keys?.toCheck.map(\.key.userId) ?? [],
                    "waiting": model.folderDetail?.keys?.yoursWaiting?.fingerprint ?? "",
                ]
                facts["journal"] = model.journal.journal.lines.map(\.sentence)
                facts["members"] = model.folderDetail?.members.map { $0.login + ($0.isPending ? "?" : "") } ?? []
                if case .removePerson(let remove) = model.sheet {
                    facts["remove"] = ["accounts": remove.accounts, "taken": remove.accountsToRemove.sorted()]
                }
                if case .addSpace(let add) = model.sheet {
                    facts["sheet"] = [
                        "mode": "\(add.mode)", "folder": add.trimmedFolder, "name": add.trimmedName, "repository": add.repository,
                        "owner": add.owner, "can": add.canConfirm, "working": add.isWorking, "github": add.gitHub?.account ?? "",
                        "failure": add.failure.map { String(localized: $0.title) + " " + ($0.technical ?? "") } ?? "",
                    ]
                }
                return facts
            }
            // A public key for the sheet that adds a person.
            DebugDriver.commands["person-key"] = { path in
                if case .addPerson(let add) = model.sheet { add.readFile(URL(fileURLWithPath: path)) }
            }
            // ⌘E on a folder, and what is typed there: the driver cannot type "/".
            DebugDriver.commands["folder-target"] = { target in
                if case .moveFolder(let move) = model.sheet { move.target = target } else { model.openMoveFolder() }
            }
            DebugDriver.commands["folder-toggle"] = { model.setFolder($0, open: !model.openFolders.contains($0)) }
            DebugDriver.facts["folders"] = {
                var facts: [String: Any] = [
                    "lines": model.folderLines.map { String(repeating: "  ", count: $0.depth) + "\($0.name) \($0.count)" }
                ]
                if case .moveFolder(let move) = model.sheet {
                    facts["move"] = [
                        "target": move.target, "completions": move.completions, "can": move.canMove,
                        "readers": move.newReaders ?? 0, "joins": move.joins,
                        "failure": move.failure.map { String(localized: $0.title) } ?? "",
                    ]
                }
                return facts
            }
            // ⌘⇧T: the driver's keys do not reach the menu.
            DebugDriver.commands["tidy"] = { _ in model.openTidy() }
            DebugDriver.facts["tidy"] = {
                guard case .tidy(let tidy) = model.sheet else { return ["open": false] }
                return [
                    "open": true, "step": "\(tidy.step)", "focus": tidy.focus, "summary": tidy.summary,
                    "lines": tidy.lines.map {
                        "\($0.state) \($0.move.from) -> \($0.move.to) new=\($0.newReaders) lost=\($0.lostReaders)"
                    },
                    "failure": tidy.failure.map { String(localized: $0.title) } ?? "",
                ]
            }
            DebugDriver.facts["share"] = {
                var facts: [String: Any] = [:]
                if let folder = model.folderDetail {
                    facts["folder"] = folder.folder
                    facts["people"] = folder.people.map { "\($0.name) mine=\($0.isMine) checked=\($0.certified != nil)" }
                    facts["lines"] = folder.lines.map { "\($0)" }
                    facts["selection"] = folder.selectedLine.map { "\($0)" } ?? ""
                    facts["failure"] = folder.failure.map { String(localized: $0.title) } ?? ""
                }
                if case .addPerson(let add) = model.sheet {
                    facts["add"] = [
                        "step": "\(add.step)", "key": add.key?.fingerprint ?? "", "read": add.hasRead,
                        "failure": add.failure.map { String(localized: $0.title) } ?? "",
                    ]
                }
                if case .removePerson(let remove) = model.sheet {
                    facts["remove"] = ["person": remove.person.name, "checked": remove.checked.sorted()]
                }
                return facts
            }
            DebugDriver.commands["screen"] = { name in
                let screens: [String: ManagerModel.Screen] = ["locked": .locked, "setup": .setup, "main": .main]
                model.forcedScreen = screens[name]
            }
            DebugDriver.commands["setup-step"] = { name in
                let steps: [String: SetupModel.Step] = ["store": .store, "key": .key, "backup": .backup, "mac": .mac]
                if let step = steps[name] { model.setup.debugShow(step) }
            }
            DebugDriver.commands["setup-import"] = { model.setup.importBackup(from: URL(fileURLWithPath: $0)) }
            DebugDriver.commands["setup-export"] = { model.setup.exportKey(to: URL(fileURLWithPath: $0)) }
            DebugDriver.commands["size"] = { text in
                let parts = text.split(separator: "x").compactMap { Double($0) }
                if parts.count == 2 { window.setContentSize(NSSize(width: parts[0], height: parts[1])) }
            }
            DebugDriver.facts["manager"] = {
                var facts: [String: Any] = [:]
                facts["visible"] = window.isVisible
                facts["key"] = window.isKeyWindow
                facts["onScreen"] = window.occlusionState.contains(.visible) && window.isOnActiveSpace
                facts["title"] = window.title
                facts["focus"] = window.firstResponder.map { String(describing: type(of: $0)) } ?? "none"
                facts["screen"] = "\(model.screen)"
                facts["section"] = "\(model.section)"
                facts["filter"] = model.filter
                facts["rows"] = model.entryRows.map(\.path)
                facts["selection"] = model.selection ?? ""
                facts["detail"] = String("\(model.detail.state)".prefix(7))
                facts["revealed"] = model.detail.reveal.isOn
                facts["editing"] = model.form != nil
                facts["formRevealed"] = model.form?.password.isRevealed ?? false
                facts["formFailure"] = model.form?.saving.failure.map { String(localized: $0.title) } ?? ""
                facts["sheet"] = model.sheet.map { String("\($0)".prefix(6)) } ?? ""
                facts["journal"] = model.journal.journal.lines.map { ($0.isPending ? "pending " : "done ") + $0.commit.message }
                facts["setupStep"] = "\(model.setup.step)"
                facts["setupFailure"] = model.setup.failure.map { String(localized: $0.title) } ?? ""
                facts["setupWorking"] = model.setup.isWorking
                if case .new(let new) = model.sheet {
                    // The path and the recipe only: never the password.
                    facts["new"] = [
                        "path": new.path, "username": new.draft.username, "url": new.draft.url, "otp": !new.draft.otp.isEmpty,
                        "kind": "\(new.kind)", "completions": new.completions, "password": !new.password.text.isEmpty,
                        "generated": new.password.isGenerated,
                        "failure": new.saving.failure.map { String(localized: $0.title) } ?? "",
                    ]
                }
                return facts
            }
        }
    #endif
}
