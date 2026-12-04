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
    private var window: NSWindow?

    init(services: Services) {
        self.services = services
    }

    /// Shows the window. `newEntry` opens it on the form for a new entry.
    func show(newEntry: Bool = false) {
        if window == nil {
            let window = NSWindow(
                contentRect: NSRect(x: 0, y: 0, width: 960, height: 640),
                styleMask: [.titled, .closable, .miniaturizable, .resizable], backing: .buffered, defer: true)
            window.title = "Chjave"
            window.isReleasedWhenClosed = false
            window.delegate = self
            window.contentView = NSHostingView(rootView: Text(verbatim: "Chjave").frame(width: 960, height: 640))
            window.center()
            self.window = window
        }
        NSApplication.shared.setActivationPolicy(.regular)
        NSApplication.shared.activate()
        window?.makeKeyAndOrderFront(nil)
    }

    func windowWillClose(_ notification: Notification) {
        NSApplication.shared.setActivationPolicy(.accessory)
    }
}
