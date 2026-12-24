import AppKit
import SwiftUI

/// The Settings window: a window of its own, opened by `⌘,` from anywhere.
///
/// Like the main window, it makes Chjave a regular app for as long as it
/// is open (see `Foreground`).
@MainActor
final class SettingsWindowController: NSObject, NSWindowDelegate {
    private let model: SettingsWindowModel
    private var window: KeyedWindow?

    /// The content, under the title bar. The sidebar has its own width.
    private static let size = NSSize(width: 920, height: 601)

    init(services: Services, setup: SetupModel) {
        model = SettingsWindowModel(services: services, setup: setup)
    }

    /// True when the menu bar already uses a key press. Given by the app
    /// delegate, which owns the menu bar.
    var isUsedByMenu: (NSEvent) -> Bool {
        get { model.isUsedByMenu }
        set { model.isUsedByMenu = newValue }
    }

    /// Shows the window, on `section` if one is asked for.
    func show(_ section: SettingsWindowModel.Section? = nil) {
        let window = window ?? makeWindow()
        if let section { model.section = section }
        Foreground.show(window)
        model.appear()
    }

    private func makeWindow() -> KeyedWindow {
        let window = KeyedWindow(
            contentRect: NSRect(origin: .zero, size: Self.size),
            styleMask: [.titled, .closable, .miniaturizable], backing: .buffered, defer: true)
        // A real title bar, in the colour of the sidebar under it.
        window.titlebarAppearsTransparent = true
        window.backgroundColor = NSColor(resource: .surface)
        window.isReleasedWhenClosed = false
        window.title = String(localized: .settingsWindowTitle)
        window.delegate = self
        window.onRawKey = { [model] event in model.record(event) || model.chooseSection(event) }
        window.onKey = { [model] stroke in model.handle(stroke) }
        model.close = { [weak window] in window?.performClose(nil) }
        window.contentView = NSHostingView(rootView: SettingsView(model: model))
        window.setContentSize(Self.size)
        window.center()
        self.window = window
        #if DEBUG
            registerForDebug(window)
        #endif
        return window
    }

    // MARK: NSWindowDelegate

    func windowDidResignKey(_ notification: Notification) {
        model.resignedKey()
    }

    func windowWillClose(_ notification: Notification) {
        model.resignedKey()
        if let window { Foreground.closed(window) }
    }

    #if DEBUG
        /// Gives the debug driver the window, a few commands and what the
        /// models hold.
        private func registerForDebug(_ window: NSWindow) {
            let model = model
            DebugDriver.windows["settings"] = window
            DebugDriver.commands["settings-section"] = { name in
                let sections: [String: SettingsWindowModel.Section] = [
                    "general": .general, "security": .security, "sync": .sync, "keys": .keys, "assistant": .assistant,
                    "tools": .tools, "about": .about,
                ]
                if let section = sections[name] { model.section = section }
            }
            // The buttons of "Terminal & browser": "link", "install chrome"…
            DebugDriver.commands["settings-tools"] = { words in
                let words = words.split(separator: " ").map(String.init)
                let request: ToolsModel.Request? =
                    switch (words.first, words.count) {
                    case ("link", 1): .link
                    case ("unlink", 1): .unlink
                    case ("install", 2): .install(browser: words[1])
                    case ("uninstall", 2): .uninstall(browser: words[1])
                    default: nil
                    }
                if let request { Task { await model.services.tools.ask(request) } }
            }
            DebugDriver.actions["settings-record"] = { model.toggleRecording() }
            DebugDriver.commands["accent"] = { name in Accent(rawValue: name).map { model.settings.accent = $0 } }
            // Writes the backup without the save panel, which a script cannot answer.
            DebugDriver.commands["settings-export"] = { path in
                Task { await model.writeBackup(to: URL(fileURLWithPath: path)) }
            }
            DebugDriver.commands["settings-public-key"] = { path in
                Task { await model.writePublicKey(to: URL(fileURLWithPath: path)) }
            }
            DebugDriver.facts["settings"] = {
                let settings = model.settings
                let hotKey = model.services.hotKey
                let health = model.setup.health
                var facts: [String: Any] = [
                    "visible": window.isVisible, "key": window.isKeyWindow, "title": window.title,
                    "section": "\(model.section)", "recording": model.isRecording,
                ]
                facts["refusal"] = model.refusal.map { "\($0)" } ?? ""
                facts["appearance"] = settings.appearance.rawValue
                facts["accent"] = settings.accent.rawValue
                facts["hotKey"] = hotKey.current.label
                facts["hotKeyFree"] = hotKey.isFree
                facts["idleLimit"] = settings.idleLimit
                facts["locksOnSleep"] = settings.locksOnSleep
                facts["clipboardLifetime"] = settings.clipboardLifetime
                facts["revealLifetime"] = settings.revealLifetime
                facts["loginItem"] = "\(model.services.loginItem.state)"
                facts["readers"] = model.readers.map(\.userId)
                facts["keys"] = health?.usableKeys.map(\.fingerprint) ?? []
                facts["tools"] = [health?.gpgVersion ?? "", health?.gitVersion ?? ""]
                facts["carried"] = model.services.tools.state.map { "\($0)" } ?? ""
                facts["version"] = model.appVersion
                facts["exportedAt"] = model.setup.exportedAt.map { "\($0)" } ?? ""
                facts["backupFailure"] = model.backupFailure.map { String(localized: $0.title) } ?? ""
                return facts
            }
        }
    #endif
}
