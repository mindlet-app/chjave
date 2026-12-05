import AppKit

/// Chjave lives in the menu bar, and becomes a regular app (Dock icon,
/// `⌘Tab`, menu bar) for as long as one of its windows is open.
@MainActor
enum Foreground {
    /// The regular windows shown so far. Held weakly: this is a note, not
    /// an owner.
    private static let windows = NSHashTable<NSWindow>.weakObjects()

    /// Shows `window` in front of everything, with the keyboard.
    static func show(_ window: NSWindow) {
        windows.add(window)
        NSApplication.shared.setActivationPolicy(.regular)
        // An app without a Dock icon is never the one in front, and the menu
        // or the panel that asked for this window has just closed. The polite
        // request (`activate()`) is refused in that case and the window would
        // open behind the others: ask to come in front whatever is there.
        bringToFront(window)
        // Becoming a regular app can take a moment: ask again if it did.
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.15) {
            if !NSApplication.shared.isActive, window.isVisible { bringToFront(window) }
        }
    }

    /// Call when `window` closes: with no window left, Chjave goes back to
    /// the menu bar.
    static func closed(_ window: NSWindow) {
        let others = windows.allObjects.filter { $0 !== window && $0.isVisible }
        if others.isEmpty { NSApplication.shared.setActivationPolicy(.accessory) }
    }

    private static func bringToFront(_ window: NSWindow) {
        NSApplication.shared.activate(ignoringOtherApps: true)
        window.makeKeyAndOrderFront(nil)
    }
}
