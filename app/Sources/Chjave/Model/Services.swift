import AppKit

/// The long-lived objects of the app, in one place: every window gets the
/// same vault, the same clipboard, the same lock.
@MainActor
final class Services {
    let vault = VaultModel()
    let clipboard: ClipboardModel
    let lock = LockModel()
    /// False when another app already holds `⌥Space`: the first launch says so.
    var hotKeyIsFree = true

    init() {
        #if DEBUG
            // Automated checks copy into a private clipboard, not yours.
            if ProcessInfo.processInfo.environment["CHJAVE_PRIVATE_CLIPBOARD"] == "1" {
                clipboard = ClipboardModel(pasteboard: NSPasteboard(name: .init("app.mindlet.chjave.debug")))
                return
            }
        #endif
        clipboard = ClipboardModel()
    }
}
