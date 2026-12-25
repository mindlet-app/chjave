import AppKit
import ChjaveCore
import ChjaveKit
import ChjaveNotices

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
    /// The command and the browser extension the app carries.
    let tools = ToolsModel()
    /// What Chjave says through macOS, when a subject was turned on.
    let notices: Notices
    /// The secrets to renew, for the menu bar and the reminders.
    let expiry: ExpiryModel
    /// What the others do in the shared spaces.
    let team: TeamModel

    init() {
        let settings = SettingsModel()
        self.settings = settings
        lock = LockModel(settings: settings)
        hotKey = HotKeyModel(settings: settings)
        assistant = AssistantModel(settings: settings)
        generator = GeneratorSettings(defaults: settings.defaults)
        notices = Notices(center: Self.noticeCenter(), defaults: settings.defaults)
        expiry = ExpiryModel(vault: vault, notices: notices)
        team = TeamModel(vault: vault, notices: notices)
        #if DEBUG
            // Automated checks copy into a private clipboard, not yours.
            if ProcessInfo.processInfo.environment["CHJAVE_PRIVATE_CLIPBOARD"] == "1" {
                clipboard = ClipboardModel(pasteboard: NSPasteboard(name: .init(DebugDriver.channel)))
                return
            }
        #endif
        clipboard = ClipboardModel()
    }

    private static func noticeCenter() -> any NoticeCenter {
        #if DEBUG
            // Automated checks never ask macOS for permission, nor show anything.
            if ProcessInfo.processInfo.environment["CHJAVE_DEFAULTS_SUITE"] != nil {
                let center = RecordingNoticeCenter()
                DebugDriver.register(center)
                return center
            }
        #endif
        return SystemNoticeCenter()
    }
}

/// Decrypting, which always goes through the lock.
extension Services {
    /// Runs `work` once Chjave is unlocked. When it locked again meanwhile,
    /// what `work` gave is dropped: nothing in clear comes back behind the
    /// locked screen.
    func unlocked<Result: Sendable>(_ work: @MainActor () async throws -> Result) async throws -> Result {
        guard await lock.ensureUnlocked() else { throw Locked() }
        let result = try await work()
        guard !lock.isLocked else { throw Locked() }
        return result
    }

    func read(_ path: String) async throws -> SecretData {
        try await unlocked { try await vault.read(path) }
    }

    func read(_ version: Version) async throws -> SecretData {
        try await unlocked { try await vault.read(version) }
    }
}
