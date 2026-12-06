import AppKit

/// The long-lived objects of the app, in one place: every window gets the
/// same vault, the same clipboard, the same lock.
@MainActor
final class Services {
    let vault = VaultModel()
    let clipboard: ClipboardModel
    let settings: SettingsModel
    let lock: LockModel
    let hotKey: HotKeyModel
    let loginItem = LoginItem()
    let assistant: AssistantModel
    /// How passwords are generated, kept from one launch to the next.
    let generator: GeneratorSettings
    /// New versions of the app. Started here, as early as Sparkle asks.
    let updates = UpdateModel()

    init() {
        let settings = SettingsModel()
        self.settings = settings
        lock = LockModel(settings: settings)
        hotKey = HotKeyModel(settings: settings)
        assistant = AssistantModel(settings: settings)
        generator = GeneratorSettings(defaults: settings.defaults)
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
