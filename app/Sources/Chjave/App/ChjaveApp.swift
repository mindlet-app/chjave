import AppKit
import ChjaveCore
import ChjaveKit

/// Where the app starts.
///
/// Chjave lives in the menu bar: no Dock icon, no window at launch. Its
/// windows, its panels and its menu bar are AppKit objects that hold
/// SwiftUI views, so the app itself is started the AppKit way: SwiftUI's
/// `App` would bring a menu bar of its own, and rebuild it over ours.
@main
enum ChjaveApp {
    @MainActor
    static func main() {
        #if !DEBUG
            // A debug build leaves the settings of the installed app alone.
            FormerIdentity.moveSettings()
        #endif
        let delegate = AppDelegate()
        // The application does not keep its delegate alive: this variable
        // does, for as long as `run` runs.
        NSApplication.shared.delegate = delegate
        NSApplication.shared.run()
    }
}

/// Owns what lives as long as the app, and connects the pieces: the
/// shortcut opens the panel, the menu opens the window, and so on.
///
/// SwiftUI describes views, but a floating panel, a menu bar item and a
/// system-wide shortcut are AppKit objects. The delegate is where the two
/// worlds meet.
@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate {
    private let services = Services()
    private var panel: PanelController?
    private var island: IslandController?
    private var statusItem: StatusItemController?
    private var manager: ManagerWindowController?
    private var settings: SettingsWindowController?
    private var menu: MainMenuController?

    func applicationDidFinishLaunching(_ notification: Notification) {
        services.settings.applyAppearance()
        // What a preview left in clear, had Chjave stopped without a word.
        PreviewFolder.eraseAll()
        let panel = PanelController(services: services)
        let manager = ManagerWindowController(services: services)
        let settings = SettingsWindowController(services: services, setup: manager.setup)
        let menu = MainMenuController(manager: manager, settings: settings, updates: services.updates)
        self.panel = panel
        self.manager = manager
        self.settings = settings
        self.menu = menu
        // A combination the menu bar already uses cannot be the global shortcut.
        settings.isUsedByMenu = { menu.uses($0) }
        panel.onNewEntry = { manager.show(newEntry: true, named: $0) }
        panel.onOpenApp = { manager.show() }
        panel.onSettings = { settings.show() }
        manager.openSettings = { settings.show($0) }
        island = IslandController(services: services) { manager.show(section: .sync) }
        statusItem = StatusItemController(
            services: services,
            actions: MenuActions(
                search: { panel.show() },
                newEntry: { manager.show(newEntry: true) },
                openApp: { manager.show() },
                copyPassword: { panel.copy(.password, of: $0) },
                openEntry: { manager.show(entry: $0.path) },
                sync: { [services] in Task { await services.vault.synchronize() } },
                lock: { [services] in services.lock.lock() },
                settings: { settings.show() },
                quit: { NSApplication.shared.terminate(nil) }))

        // A click on a notice: its target is the path of an entry,
        // or of a folder.
        services.notices.onOpen = { manager.show(entry: $0) }
        services.expiry.start()
        services.team.start()
        services.tools.repair()

        // ⌥Space from anywhere, or the shortcut chosen in the settings.
        services.hotKey.start { panel.toggle() }
        #if DEBUG
            DebugDriver.start(panel: panel, island: island, manager: manager, services: services)
            DebugDriver.actions["settings"] = { settings.show() }
            let updates = services.updates
            DebugDriver.actions["update-check"] = { updates.check() }
            DebugDriver.actions["update-act"] = { updates.act() }
            DebugDriver.facts["updates"] = {
                let state: String =
                    switch updates.state {
                    case .idle: "idle"
                    case .available(let version): "available " + version
                    case .ready(let version): "ready " + version
                    }
                return [
                    "enabled": updates.isEnabled, "working": updates.isWorking, "state": state,
                    "canCheck": updates.canCheck, "lastCheck": updates.lastCheck?.description ?? "",
                ] as [String: Any]
            }
        #endif
        panel.show()
    }

    /// Opening the app again (Finder, Spotlight) shows the panel.
    func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows: Bool) -> Bool {
        if !hasVisibleWindows { panel?.show() }
        return true
    }

    /// A secret never outlives the app in the clipboard.
    func applicationWillTerminate(_ notification: Notification) {
        services.clipboard.clearIfOurs()
        PreviewFolder.eraseAll()
    }
}
