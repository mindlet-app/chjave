import AppKit
import Carbon.HIToolbox
import ChjaveCore
import SwiftUI

/// Where the app starts.
///
/// Chjave lives in the menu bar: no Dock icon, no window at launch. SwiftUI
/// still wants one scene, and gives the app its standard menus in exchange
/// (that is what makes `⌘V` work in a text field). `Settings` is the scene
/// that opens nothing by itself; its menu item is removed until there are
/// settings to show.
@main
struct ChjaveApp: App {
    @NSApplicationDelegateAdaptor private var delegate: AppDelegate

    var body: some Scene {
        Settings { EmptyView() }
            .commands {
                CommandGroup(replacing: .appSettings) {}
            }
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
    private var hotKey: GlobalHotKey?

    func applicationDidFinishLaunching(_ notification: Notification) {
        let panel = PanelController(services: services)
        let manager = ManagerWindowController(services: services)
        self.panel = panel
        self.manager = manager
        panel.onNewEntry = { manager.show(newEntry: true, named: $0) }
        panel.onOpenApp = { manager.show() }
        island = IslandController(clipboard: services.clipboard)
        statusItem = StatusItemController(
            services: services,
            actions: MenuActions(
                search: { panel.show() },
                newEntry: { manager.show(newEntry: true) },
                openApp: { manager.show() },
                copyPassword: { panel.copy(.password, of: $0) },
                sync: { [services] in Task { await services.vault.synchronize() } },
                lock: { [services] in services.lock.lock() },
                quit: { NSApplication.shared.terminate(nil) }))

        // ⌥Space, from anywhere.
        hotKey = GlobalHotKey(key: kVK_Space, modifiers: optionKey) { panel.toggle() }
        if hotKey == nil {
            NSLog("Chjave: ⌥Space is not available, another app holds it.")
            services.hotKeyIsFree = false
        }
        #if DEBUG
            DebugDriver.start(panel: panel, island: island, manager: manager, services: services)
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
    }
}
