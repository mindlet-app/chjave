import AppKit
import ChjaveCore
import ChjaveKit
import Observation
import UniformTypeIdentifiers

/// The first launch, in four steps: the store, the key, its backup, the Mac.
///
/// It starts from what is already on the machine. `inspectHealth` looks for
/// the store, the keys and Git before anything is drawn, so someone who
/// already uses `pass` only has to confirm.
///
/// Where the person stopped is written in Chjave's own folder: closing the
/// window loses nothing.
@MainActor
@Observable
final class SetupModel {
    enum Step: Int, CaseIterable {
        case store, key, backup, mac
    }

    enum StoreChoice: String, Codable {
        /// Use the store that is already there.
        case found
        /// Make an empty one, here.
        case create
        /// Copy one from a Git address.
        case clone
    }

    enum KeyChoice: Hashable {
        /// A key pair GnuPG already holds, by fingerprint.
        case existing(String)
        case create
        case importBackup
    }

    /// A key of the keyring, and whether it can be picked.
    struct KeyOption: Identifiable {
        let key: KeyInfo
        /// True when the store is encrypted for this key.
        let opensStore: Bool
        let isSelectable: Bool

        var id: String { key.fingerprint }
    }

    /// Nil until the machine was looked at once.
    private(set) var isNeeded: Bool?
    private(set) var health: Health?
    private(set) var step = Step.store

    var storeChoice = StoreChoice.found
    /// The Git address of a store that lives elsewhere.
    var cloneAddress = ""
    var keyChoice: KeyChoice?
    /// For a new key: who it belongs to.
    var keyName = ""
    var keyEmail = ""
    var passphraseNoted = false {
        didSet {
            record.passphraseNoted = passphraseNoted
            save()
        }
    }

    private(set) var failure: Failure?
    private(set) var isWorking = false

    private let services: Services
    private var record = Record()

    init(services: Services) {
        self.services = services
        record = Self.load()
        passphraseNoted = record.passphraseNoted
    }

    let storePath = defaultStorePath()
    /// How many folders the store holds, once it was read.
    var folderCount: Int { services.vault.folders.count }
    var hotKey: HotKeyModel { services.hotKey }
    var launchesAtLogin: Bool { services.loginItem.state == .on }
    var exportedAt: Date? { record.exportedAt }

    /// The key picked at the second step.
    var chosenKey: KeyInfo? {
        health?.secretKeys.first { $0.fingerprint == record.keyFingerprint }
    }

    /// The key a backup is made of: the one picked at the second step, else
    /// the first that opens the store (a store set up before Chjave).
    var backupKey: KeyInfo? {
        chosenKey ?? health?.usableKeys.first
    }

    /// A folder is a store once it says who it is encrypted for. A folder
    /// without a `.gpg-id`, the copy of some other repository for example,
    /// is not one: nothing in it can be opened or added to.
    var hasStore: Bool {
        guard let health else { return false }
        return health.storeExists && !health.recipients.isEmpty
    }

    // MARK: What the steps offer

    var storeChoices: [StoreChoice] {
        hasStore ? [.found] : [.create, .clone]
    }

    var keyOptions: [KeyOption] {
        guard let health else { return [] }
        let usable = Set(health.usableKeys.map(\.fingerprint))
        return health.secretKeys.map { key in
            let opens = usable.contains(key.fingerprint)
            // A store that does not exist yet can be created for any key.
            return KeyOption(key: key, opensStore: opens, isSelectable: opens || !hasStore)
        }
    }

    /// A new key cannot open a store that already exists: only offered when
    /// the store is created here.
    var canCreateKey: Bool { !hasStore }

    var keyChoices: [KeyChoice] {
        keyOptions.filter(\.isSelectable).map { .existing($0.key.fingerprint) }
            + (canCreateKey ? [.create] : []) + [.importBackup]
    }

    var canAdvance: Bool {
        guard !isWorking else { return false }
        switch step {
        case .store: return storeChoice != .clone || cloneAddress.nonBlank != nil
        case .key:
            if keyChoice == .create { return keyName.nonBlank != nil && keyEmail.nonBlank != nil }
            return keyChoice != nil
        case .backup: return exportedAt != nil || passphraseNoted
        case .mac: return true
        }
    }

    // MARK: Moving through the steps

    /// Looks at the machine: GnuPG, the store, the keys, Git. No passphrase
    /// is asked for, nothing is decrypted.
    func refresh() async {
        let path = storePath
        let health = await Self.background { inspectHealth(storePath: path) }
        self.health = health
        let isReady = hasStore && !health.usableKeys.isEmpty
        let needed = !(record.isComplete && isReady)
        if needed, isNeeded != true { resume(isReady: isReady) }
        isNeeded = needed
        settleChoices()
    }

    func advance() {
        guard canAdvance else { return }
        failure = nil
        switch step {
        case .store:
            if storeChoice == .clone { cloneStore() } else { go(to: .key) }
        case .key:
            switch keyChoice {
            case .existing(let fingerprint): use(fingerprint)
            case .create: createKey()
            case .importBackup: chooseBackupFile()
            case nil: break
            }
        case .backup: go(to: .mac)
        case .mac: finish()
        }
    }

    func back() {
        guard !isWorking, let previous = Step(rawValue: step.rawValue - 1) else { return }
        failure = nil
        go(to: previous)
    }

    /// Leaves the backup for later.
    func postponeBackup() {
        guard step == .backup, !isWorking else { return }
        go(to: .mac)
    }

    /// Moves the choice of the current step up (-1) or down (+1).
    func moveChoice(by offset: Int) {
        switch step {
        case .store:
            let choices = storeChoices
            guard let index = choices.firstIndex(of: storeChoice) else { return }
            storeChoice = choices[min(max(index + offset, 0), choices.count - 1)]
        case .key:
            let choices = keyChoices
            let index = keyChoice.flatMap { choices.firstIndex(of: $0) } ?? 0
            keyChoice = choices[min(max(index + offset, 0), choices.count - 1)]
        case .backup, .mac: break
        }
    }

    func handle(_ stroke: KeyStroke) -> Bool {
        switch stroke {
        case KeyStroke(key: .up): moveChoice(by: -1)
        case KeyStroke(key: .down): moveChoice(by: 1)
        case KeyStroke(key: .enter): advance()
        case KeyStroke(key: .left, command: true): back()
        case KeyStroke(key: .right, command: true) where step == .backup: postponeBackup()
        case .command("e") where step == .backup: chooseExportFile()
        default: return false
        }
        return true
    }

    private func go(to step: Step) {
        self.step = step
        record.step = step.rawValue
        record.storeChoice = storeChoice
        save()
        settleChoices()
    }

    /// Picks the step to come back to: the one written down, unless what it
    /// relied on is gone.
    private func resume(isReady: Bool) {
        storeChoice = record.storeChoice ?? .found
        var step = record.isComplete ? Step.store : Step(rawValue: record.step) ?? .store
        if step.rawValue > Step.key.rawValue, !isReady { step = .key }
        if step == .key, !hasStore, storeChoice != .create { step = .store }
        self.step = step
    }

    /// Makes sure the selected option of each step is one that exists.
    private func settleChoices() {
        if !storeChoices.contains(storeChoice) { storeChoice = storeChoices[0] }
        if let keyChoice, keyChoices.contains(keyChoice) { return }
        let own = keyOptions.first { $0.opensStore } ?? keyOptions.first { $0.isSelectable }
        keyChoice = own.map { .existing($0.key.fingerprint) } ?? keyChoices.first
    }

    private func finish() {
        record.isComplete = true
        save()
        isNeeded = false
        Task { await services.vault.reload() }
    }

    // MARK: The store

    private func cloneStore() {
        let address = cloneAddress.trimmingCharacters(in: .whitespaces)
        let path = storePath
        work {
            _ = try await Self.background { try ChjaveCore.cloneStore(url: address, storePath: path) }
            await self.refresh()
            // A repository that is not a store: say so here rather than offer keys for nothing.
            guard self.hasStore else {
                self.failure = Failure(
                    label: .errorLabelStore, title: .setupStoreCloneEmptyTitle,
                    detail: .setupStoreCloneEmptyDetail(path: Formats.tilde(path)))
                return
            }
            self.go(to: .key)
        }
    }

    // MARK: The key

    /// Takes the key `fingerprint`. A store to create is created now, for
    /// that key: a store cannot exist without knowing who it is encrypted for.
    private func use(_ fingerprint: String) {
        let path = storePath
        let mustCreate = !hasStore
        work {
            if mustCreate {
                try await Self.background { try createStore(storePath: path, recipients: [fingerprint]) }
                await self.refresh()
            }
            self.record.keyFingerprint = fingerprint
            await self.services.vault.reload()
            self.go(to: .backup)
        }
    }

    /// GnuPG makes the key and asks for its passphrase in its own dialog.
    private func createKey() {
        let name = keyName.trimmingCharacters(in: .whitespaces)
        let email = keyEmail.trimmingCharacters(in: .whitespaces)
        work {
            let key = try await Self.background { try generateKey(name: name, email: email) }
            await self.refresh()
            self.keyChoice = .existing(key.fingerprint)
        }
    }

    private func chooseBackupFile() {
        let panel = NSOpenPanel()
        panel.canChooseDirectories = false
        panel.allowsMultipleSelection = false
        guard panel.runModal() == .OK, let file = panel.url else { return }
        importBackup(from: file)
    }

    /// Reads a key backup into GnuPG, then selects the key it brought.
    func importBackup(from file: URL) {
        let path = file.path(percentEncoded: false)
        work {
            let keys = try await Self.background { try importKeys(file: path) }
            await self.refresh()
            let brought = Set(keys.map(\.fingerprint))
            if let option = self.keyOptions.first(where: { brought.contains($0.key.fingerprint) && $0.isSelectable }) {
                self.keyChoice = .existing(option.key.fingerprint)
            }
        }
    }

    // MARK: The backup

    func chooseExportFile() {
        guard let file = askBackupFile() else { return }
        exportKey(to: file)
    }

    func exportKey(to file: URL) {
        work { try await self.writeBackup(to: file) }
    }

    /// Asks where to save the backup of the key. Nil when the person gives up.
    func askBackupFile() -> URL? {
        guard let key = backupKey else { return nil }
        let panel = NSSavePanel()
        panel.nameFieldStringValue = "chjave-" + key.fingerprint.suffix(8).lowercased() + ".asc"
        panel.allowedContentTypes = [UTType(filenameExtension: "asc") ?? .data]
        return panel.runModal() == .OK ? panel.url : nil
    }

    /// Writes the private key to `file`, and remembers the date. The file
    /// stays protected by the passphrase of the key. The Settings window
    /// saves its backups through here too.
    func writeBackup(to file: URL) async throws {
        guard let fingerprint = backupKey?.fingerprint else { return }
        let path = file.path(percentEncoded: false)
        try await Self.background { try exportSecretKey(fingerprint: fingerprint, file: path) }
        record.exportedAt = .now
        save()
    }

    /// Asks where to save the public key. The name of the file says whose it is.
    func askPublicKeyFile() -> URL? {
        guard let key = backupKey else { return nil }
        let panel = NSSavePanel()
        panel.nameFieldStringValue =
            Identity.name(of: key.userId).lowercased().replacing(" ", with: "-") + "-public.asc"
        panel.allowedContentTypes = [UTType(filenameExtension: "asc") ?? .data]
        return panel.runModal() == .OK ? panel.url : nil
    }

    func writePublicKey(to file: URL) async throws {
        guard let fingerprint = backupKey?.fingerprint else { return }
        let path = file.path(percentEncoded: false)
        try await Self.background { try exportPublicKey(fingerprint: fingerprint, file: path) }
    }

    // MARK: The Mac

    /// Adds Chjave to the apps macOS opens at login, or removes it.
    func setLaunchesAtLogin(_ wanted: Bool) {
        services.loginItem.set(wanted)
        failure = services.loginItem.failure
    }

    // MARK: Plumbing

    /// Runs one slow step, shows that it is running, and keeps its error.
    private func work(_ step: @escaping @MainActor () async throws -> Void) {
        guard !isWorking else { return }
        isWorking = true
        failure = nil
        Task {
            do {
                try await step()
            } catch {
                failure = Failure(error)
            }
            isWorking = false
        }
    }

    @concurrent
    private nonisolated static func background<T: Sendable>(_ work: @Sendable () throws -> T) async rethrows -> T {
        try work()
    }

    /// What is kept between two launches.
    private struct Record: Codable {
        var isComplete = false
        var step = 0
        var storeChoice: StoreChoice?
        var keyFingerprint: String?
        var exportedAt: Date?
        var passphraseNoted = false
    }

    private static var file: URL {
        URL(fileURLWithPath: defaultDataDir()).appending(path: "setup.json")
    }

    private static func load() -> Record {
        guard let data = try? Data(contentsOf: file) else { return Record() }
        return (try? JSONDecoder().decode(Record.self, from: data)) ?? Record()
    }

    private func save() {
        let file = Self.file
        try? FileManager.default.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
        try? encoder.encode(record).write(to: file, options: .atomic)
    }

    #if DEBUG
        /// Lets a script look at one step without walking to it.
        func debugShow(_ step: Step) {
            self.step = step
            settleChoices()
        }
    #endif
}
