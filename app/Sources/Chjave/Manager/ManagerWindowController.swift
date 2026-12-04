import AppKit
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
    private var window: ManagerWindow?

    init(services: Services) {
        self.services = services
        model = ManagerModel(services: services)
    }

    /// Shows the window. `newEntry` opens it on the form for a new entry,
    /// whose name starts with `name`.
    func show(newEntry: Bool = false, named name: String = "") {
        let window = window ?? makeWindow()
        // With a main window open Chjave is a regular app: Dock icon, ⌘Tab.
        NSApplication.shared.setActivationPolicy(.regular)
        // An app without a Dock icon is never the one in front, and the menu
        // or the panel that asked for this window has just closed. The polite
        // request (`activate()`) is refused in that case and the window would
        // open behind the others: ask to come in front whatever is there.
        bringToFront(window)
        // Becoming a regular app can take a moment: ask again if it did.
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.15) { [weak self] in
            if !NSApplication.shared.isActive { self?.bringToFront(window) }
        }
        model.appear()
        if newEntry { openNewEntry(named: name) }
    }

    private func bringToFront(_ window: NSWindow) {
        NSApplication.shared.activate(ignoringOtherApps: true)
        window.makeKeyAndOrderFront(nil)
    }

    private func makeWindow() -> ManagerWindow {
        let window = ManagerWindow(
            contentRect: NSRect(x: 0, y: 0, width: 1180, height: 721),
            styleMask: [.titled, .closable, .miniaturizable, .resizable], backing: .buffered, defer: true)
        // A real title bar, in the colour of the sidebar under it.
        window.titlebarAppearsTransparent = true
        window.backgroundColor = NSColor(resource: .surface)
        window.isReleasedWhenClosed = false
        window.delegate = self
        window.onKey = { [model] stroke in model.handle(stroke) }
        window.contentView = NSHostingView(rootView: ManagerView(model: model))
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
        withObservationTracking {
            window?.title = model.screen == .setup ? String(localized: .setupWindowTitle) : "Chjave"
        } onChange: { [weak self] in
            Task { @MainActor in self?.followScreen() }
        }
    }

    /// Opens the sheet for a new entry once the window knows what to show:
    /// at launch the store is still being looked at.
    private func openNewEntry(named name: String) {
        Task {
            for _ in 0..<40 where model.screen == .loading {
                try? await Task.sleep(for: .milliseconds(50))
            }
            model.newEntry(named: name)
        }
    }

    // MARK: NSWindowDelegate

    func windowDidBecomeKey(_ notification: Notification) {
        // The footer of the window says what was copied: no second banner.
        services.clipboard.isShownInWindow = true
    }

    func windowDidResignKey(_ notification: Notification) {
        services.clipboard.isShownInWindow = false
        model.resignedKey()
    }

    func windowWillClose(_ notification: Notification) {
        services.clipboard.isShownInWindow = false
        model.resignedKey()
        NSApplication.shared.setActivationPolicy(.accessory)
    }

    #if DEBUG
        /// Gives the debug driver the window, a few actions and what the
        /// model holds. Nothing secret is reported.
        private func registerForDebug(_ window: NSWindow) {
            let model = model
            DebugDriver.windows["manager"] = window
            DebugDriver.commands["select"] = { model.select($0) }
            DebugDriver.commands["section"] = { name in
                switch name {
                case "all": model.section = .all
                case "otp": model.section = .otp
                case "recents": model.section = .recents
                case "sync": model.section = .sync
                default: model.section = .folder(name)
                }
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
                facts["revealed"] = model.detail.isRevealed
                facts["editing"] = model.form != nil
                facts["formRevealed"] = model.form?.isRevealed ?? false
                facts["formFailure"] = model.form?.failure.map { String(localized: $0.title) } ?? ""
                facts["sheet"] = model.sheet.map { String("\($0)".prefix(6)) } ?? ""
                facts["journal"] = model.journal.lines.map { ($0.isPending ? "pending " : "done ") + $0.commit.message }
                facts["setupStep"] = "\(model.setup.step)"
                facts["setupFailure"] = model.setup.failure.map { String(localized: $0.title) } ?? ""
                facts["setupWorking"] = model.setup.isWorking
                if case .new(let new) = model.sheet {
                    // The path and the recipe only: never the password.
                    facts["new"] = [
                        "path": new.path, "username": new.username, "url": new.url, "otp": !new.otpUri.isEmpty,
                        "length": new.generator.length, "generated": new.generator.isGenerated,
                        "failure": new.failure.map { String(localized: $0.title) } ?? "",
                    ]
                }
                return facts
            }
        }
    #endif
}

/// The window itself. It reads every key press before the text fields do,
/// and offers it to the model: one place decides what a shortcut does,
/// whether the keyboard is in a field or not.
final class ManagerWindow: NSWindow {
    /// Return false to let the key through.
    var onKey: ((KeyStroke) -> Bool)?

    override func sendEvent(_ event: NSEvent) {
        // While an input method is composing (accents, Japanese…), arrows,
        // Return and Escape belong to it.
        let isComposing = (firstResponder as? NSTextView)?.hasMarkedText() ?? false
        if !isComposing, let stroke = KeyStroke(event) {
            if onKey?(stroke) == true { return }
            // ⌘W closes the window, as everywhere. Chjave has no File menu
            // to carry that shortcut, so the window answers it itself.
            if stroke == .command("w") {
                performClose(nil)
                return
            }
        }
        super.sendEvent(event)
    }
}
