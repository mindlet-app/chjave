import AppKit
import Carbon.HIToolbox
import SwiftUI

/// Where the app starts. Chjave has no Dock icon and no main window yet:
/// it is a menu bar item and a floating panel.
@main
struct ChjaveApp: App {
    @NSApplicationDelegateAdaptor private var delegate: AppDelegate

    var body: some Scene {
        MenuBarExtra("Chjave", systemImage: "key") {
            Button("Open Chjave") { delegate.showPanel() }
                .keyboardShortcut(.space, modifiers: .option)
            Divider()
            Button("Quit Chjave") { NSApplication.shared.terminate(nil) }
                .keyboardShortcut("q")
        }
    }
}

/// Owns what lives as long as the app: the model, the panel, the shortcut.
///
/// SwiftUI describes scenes, but a floating panel and a system-wide shortcut
/// are AppKit objects. The delegate is where the two worlds meet.
@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate {
    private let store = StoreModel()
    private var panel: PanelController?
    private var hotKey: GlobalHotKey?

    func applicationDidFinishLaunching(_ notification: Notification) {
        let panel = PanelController(store: store)
        self.panel = panel
        // ⌥Space, from anywhere.
        hotKey = GlobalHotKey(key: kVK_Space, modifiers: optionKey) { [weak panel] in
            panel?.toggle()
        }
        if hotKey == nil {
            NSLog("Chjave: ⌥Space is not available, another app holds it.")
        }
        #if DEBUG
            DebugDriver.start(panel: panel, store: store)
        #endif
        panel.show()
    }

    /// Opening the app again (Finder, Spotlight) shows the panel.
    func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows: Bool) -> Bool {
        showPanel()
        return false
    }

    func showPanel() {
        panel?.show()
    }
}
