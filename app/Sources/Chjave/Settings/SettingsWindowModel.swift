import AppKit
import ChjaveCore
import ChjaveKit
import Observation

/// What the Settings window holds: the section in front, the shortcut
/// being recorded, and what it read about the keys and the tools.
///
/// The choices themselves live in `SettingsModel`, which outlives the
/// window; the views write to it directly.
@MainActor
@Observable
final class SettingsWindowModel {
    enum Section: Int, CaseIterable {
        case general, security, sync, keys, assistant, tools, about
    }

    /// Why the combination just pressed was not taken as the shortcut.
    enum Refusal: Equatable {
        /// A key alone, or with Shift only: it has to stay a letter.
        case needsModifier
        /// One of Chjave's own shortcuts, by its name: "⌘S".
        case usedByChjave(String)
        /// macOS, or another app, already answers it.
        case taken(String)
    }

    /// Where the code is published.
    static let sourceAddress = URL(string: "https://github.com/mindlet-org/chjave")!

    let services: Services
    /// What the first launch knows: the keys of this Mac, the last backup.
    let setup: SetupModel

    var section = Section.general
    private(set) var isRecording = false
    private(set) var refusal: Refusal?
    /// The people the store is encrypted for.
    private(set) var readers: [KeyInfo] = []
    private(set) var backupFailure: Failure?
    private(set) var isSavingBackup = false

    /// Set by the window: closes it.
    @ObservationIgnored var close: () -> Void = {}
    /// True when the menu bar already uses this key press.
    @ObservationIgnored var isUsedByMenu: (NSEvent) -> Bool = { _ in false }

    init(services: Services, setup: SetupModel) {
        self.services = services
        self.setup = setup
    }

    var settings: SettingsModel { services.settings }
    var vault: VaultModel { services.vault }

    // MARK: Life of the window

    /// Called each time the window comes on screen: what it shows is read
    /// again, since most of it can change outside Chjave.
    func appear() {
        services.loginItem.refresh()
        services.assistant.refresh()
        Task { await services.notices.refresh() }
        if section == .tools { Task { await services.tools.refresh() } }
        Task {
            await setup.refresh()
            await vault.reload()
            // A name that cannot exist as an entry: this reads the root `.gpg-id`.
            readers = await vault.readers(of: "x")
        }
    }

    /// The window lost the keyboard, or closed: nothing stays half done.
    func resignedKey() {
        stopRecording()
    }

    // MARK: Keys

    func handle(_ stroke: KeyStroke) -> Bool {
        switch stroke {
        case KeyStroke(key: .escape): close()
        case .command("o") where section == .about: openSource()
        default: return false
        }
        return true
    }

    /// `⌘1` to `⌘7`: the sections, in the order of the sidebar. Offered
    /// before the menu bar, whose `⌘1`, `⌘3` and `⌘4` belong to the main
    /// window: greyed out here, AppKit would swallow them on some layouts.
    func chooseSection(_ event: NSEvent) -> Bool {
        guard let stroke = KeyStroke(event), stroke.command, !stroke.shift, case .character(let character) = stroke.key,
            let number = Int(character), let section = Section(rawValue: number - 1)
        else { return false }
        self.section = section
        return true
    }

    // MARK: Notices

    /// The page of System Settings where macOS lets Chjave notify, or not.
    func openNoticeSettings() {
        let page = "x-apple.systempreferences:com.apple.Notifications-Settings.extension?id="
        guard let url = URL(string: page + (Bundle.main.bundleIdentifier ?? "")) else { return }
        NSWorkspace.shared.open(url)
    }

    // MARK: The global shortcut

    /// Starts listening for the next combination, or gives up.
    func toggleRecording() {
        if isRecording {
            stopRecording()
        } else {
            refusal = nil
            isRecording = true
            // Pressed now, the shortcut in place must come here, not open the panel.
            services.hotKey.suspend()
        }
    }

    /// Offered every key press of the window. While recording, each one is
    /// an attempt; `ESC` gives up.
    func record(_ event: NSEvent) -> Bool {
        guard isRecording else { return false }
        if KeyStroke(event) == KeyStroke(key: .escape) {
            stopRecording()
            return true
        }
        guard let hotKey = HotKey(event) else {
            refusal = .needsModifier
            return true
        }
        if isUsedByMenu(event) {
            refusal = .usedByChjave(hotKey.label)
            return true
        }
        refusal = services.hotKey.change(to: hotKey) ? nil : .taken(hotKey.label)
        stopRecording()
        return true
    }

    private func stopRecording() {
        guard isRecording else { return }
        isRecording = false
        // The shortcut in place comes back, changed or not.
        services.hotKey.resume()
    }

    // MARK: Sync

    func synchronize() {
        Task { await vault.synchronize() }
    }

    // MARK: The public key

    /// Asks where, then writes the public key there: what someone needs to
    /// share a folder with you. Nothing secret in it, so nothing to unlock.
    func savePublicKey() {
        guard let file = setup.askPublicKeyFile() else { return }
        Task { await writePublicKey(to: file) }
    }

    func writePublicKey(to file: URL) async {
        backupFailure = nil
        do {
            try await setup.writePublicKey(to: file)
        } catch {
            backupFailure = Failure(error)
        }
    }

    // MARK: The backup of the key

    /// Asks where, then writes the private key there. Chjave has to be
    /// unlocked: a backup is not handed to whoever finds the Mac open.
    func saveBackup() {
        guard !isSavingBackup else { return }
        Task {
            guard await services.lock.ensureUnlocked(), let file = setup.askBackupFile() else { return }
            await writeBackup(to: file)
        }
    }

    func writeBackup(to file: URL) async {
        isSavingBackup = true
        backupFailure = nil
        do {
            try await setup.writeBackup(to: file)
        } catch {
            backupFailure = Failure(error)
        }
        isSavingBackup = false
    }

    // MARK: About

    /// "0.1.0 (1)", read from the app itself.
    var appVersion: String {
        let info = Bundle.main.infoDictionary
        let version = info?["CFBundleShortVersionString"] as? String ?? "?"
        let build = info?["CFBundleVersion"] as? String ?? "?"
        return "\(version) (\(build))"
    }

    func openSource() {
        NSWorkspace.shared.open(Self.sourceAddress)
    }

    /// The licence of Chjave itself, the GNU GPL, shipped inside the app.
    func openCodeLicence() {
        show(Bundle.main.url(forResource: "LICENSE", withExtension: nil))
    }

    /// The licence of the two typefaces, shipped inside the app.
    func openFontLicence() {
        show(Bundle.main.url(forResource: "OFL", withExtension: "txt"))
    }

    /// The licence of Sparkle, which installs the updates, shipped inside the app.
    func openUpdaterLicence() {
        show(Bundle.main.url(forResource: "Sparkle", withExtension: "txt"))
    }

    /// Opens a text file of the app in TextEdit: `LICENSE` has no extension,
    /// so the Mac would not know which app reads it.
    private func show(_ file: URL?) {
        guard let file else { return }
        guard let textEdit = NSWorkspace.shared.urlForApplication(withBundleIdentifier: "com.apple.TextEdit") else {
            NSWorkspace.shared.open(file)
            return
        }
        NSWorkspace.shared.open([file], withApplicationAt: textEdit, configuration: NSWorkspace.OpenConfiguration())
    }
}
