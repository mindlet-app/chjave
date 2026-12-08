import ChjaveCore
import Foundation
import LocalAuthentication
import Observation

/// The password store, as the screens of the iPhone see it.
///
/// It owns the keyring (the OpenPGP keys, in memory) and the `Vault`, the
/// Rust object behind the bridge, opened with OpenPGP and Git in this
/// process. Every call into Rust runs off the main thread: unlocking a key
/// and syncing take time.
@MainActor
@Observable
final class VaultModel {
    enum Stage: Equatable {
        /// No store or no key yet: the first launch.
        case setup
        /// Everything is here; the key waits for Face ID or its passphrase.
        case locked
        case open
    }

    private(set) var stage: Stage
    /// Every entry, the most used first.
    private(set) var entries: [Entry] = []
    /// Where the store stands against its remote.
    private(set) var syncStatus: SyncStatus?
    private(set) var syncActivity: SyncActivity = .idle
    /// The banner after a copy.
    var notice: CopyNotice?
    /// The person's key, as imported.
    private(set) var key: KeyInfo?

    /// The OpenPGP keys of this iPhone. One for the life of the app: the
    /// setup fills it, unlocking opens it, locking wipes the opened copy.
    let keyring = Keyring()

    private var vault: Vault?
    private var leftAt: Date?

    init() {
        let ready = Places.hasStore && Keychain.contains(.secretKey)
        stage = ready ? .locked : .setup
        if ready { loadKey() }
    }

    // MARK: Locking

    var canUseFaceID: Bool {
        Preferences.faceID && Keychain.contains(.passphrase)
    }

    /// Face ID, then the passphrase it releases, then the key.
    func unlockWithFaceID() async throws {
        let context = LAContext()
        context.localizedFallbackTitle = String(localized: "Enter the passphrase")
        try await context.evaluatePolicy(
            .deviceOwnerAuthenticationWithBiometrics,
            localizedReason: String(localized: "Open your vault")
        )
        guard let passphrase = try Keychain.text(.passphrase, context: context) else {
            throw UnlockError.noSavedPassphrase
        }
        try await unlock(passphrase: passphrase)
    }

    func unlock(passphrase: String) async throws {
        let keyring = keyring
        try await Self.background { try keyring.unlock(passphrase: passphrase) }
        try open()
    }

    /// After the setup, with a key it just unlocked.
    func finishSetup() throws {
        // The keyring already holds the key, opened: importing it again
        // would replace it with a locked copy.
        key = keyring.secretKeys().first
        try open()
    }

    func lock() {
        keyring.lock()
        vault = nil
        entries = []
        notice = nil
        syncStatus = nil
        syncActivity = .idle
        stage = .locked
    }

    /// The app went to the background: the vault locks when it comes back
    /// too late, or at once if the delay is zero.
    func didLeave() {
        guard stage == .open else { return }
        leftAt = .now
        if Preferences.lockDelay == 0 { lock() }
    }

    func didReturn() {
        defer { leftAt = nil }
        guard stage == .open, let leftAt else { return }
        if Date.now.timeIntervalSince(leftAt) >= Double(Preferences.lockDelay) {
            lock()
        } else {
            Task { await synchronize() }
        }
    }

    /// Forgets the store, the keys and the settings of this iPhone.
    func eraseEverything() {
        lock()
        keyring.clear()
        for item in Keychain.Item.allCases { Keychain.delete(item) }
        Places.erase()
        Preferences.reset()
        key = nil
        stage = .setup
    }

    // MARK: Reading

    func reload() async {
        guard let vault else { return }
        entries = (try? await Self.background { try vault.entries() }) ?? []
        syncStatus = try? await Self.background { try vault.syncStatus() }
    }

    /// Decrypts an entry, and remembers that it was used.
    func read(_ path: String) async throws -> SecretData {
        let vault = try opened()
        let secret = try await Self.background { try vault.read(path: path) }
        vault.markUsed(path: path)
        return secret
    }

    func search(_ query: String) -> [SearchHit] {
        searchEntries(entries: entries, query: query)
    }

    /// The folders that hold entries, each with how many it holds,
    /// subfolders included.
    var folders: [(name: String, count: Int)] {
        var counts: [String: Int] = [:]
        for entry in entries where !entry.folder.isEmpty {
            var folder = entry.folder
            while true {
                counts[folder, default: 0] += 1
                guard let slash = folder.lastIndex(of: "/") else { break }
                folder = String(folder[..<slash])
            }
        }
        return counts.keys.sorted { $0.localizedStandardCompare($1) == .orderedAscending }.map { ($0, counts[$0] ?? 0) }
    }

    func entries(in folder: String) -> [Entry] {
        entries.filter { $0.folder == folder || $0.folder.hasPrefix(folder + "/") }
    }

    // MARK: Copying

    /// Copies a field of an entry, decrypting it first.
    func copy(_ kind: CopyNotice.Kind, of path: String) async throws {
        let secret = try await read(path)
        let value: String? = switch kind {
        case .password: secret.password
        case .username: secret.username
        case .address: secret.url
        case .code: try secret.otpUri.map { try otpCode(uri: $0, unixSeconds: Self.now).code }
        }
        guard let value, !value.isEmpty else { throw VaultError.NoOtp }
        copy(value, as: kind, of: path)
    }

    /// Copies a value already decrypted.
    func copy(_ value: String, as kind: CopyNotice.Kind, of path: String) {
        let delay = Preferences.clipboardDelay
        Clipboard.copy(value, for: delay)
        notice = CopyNotice(kind: kind, path: path, until: .now.addingTimeInterval(Double(delay)))
    }

    func clearClipboard() {
        Clipboard.clear()
        notice = nil
    }

    // MARK: Syncing

    /// Receives what the remote has, then sends what it lacks.
    func synchronize() async {
        guard let vault, syncActivity != .syncing else { return }
        syncActivity = .syncing
        do {
            let report = try await Self.background { try vault.sync() }
            syncActivity = .idle
            if !report.received.isEmpty || !report.sent.isEmpty {
                entries = (try? await Self.background { try vault.entries() }) ?? entries
            }
        } catch let error as VaultError {
            syncActivity = .failed(error)
        } catch {
            syncActivity = .failed(.Io(message: error.localizedDescription))
        }
        syncStatus = try? await Self.background { try vault.syncStatus() }
    }

    // MARK: The setup's tools

    /// How the store reaches its remote, from the keychain and the settings.
    func access() -> GitAccess {
        let author = key.map { Self.author(of: $0.userId) }
        let sshKey = try? Keychain.text(.sshKey)
        return GitAccess(
            sshPrivateKey: sshKey,
            sshPublicKey: sshKey.flatMap { try? sshPublicKey(privateKey: $0).publicKey },
            httpsUsername: Preferences.httpsUser.isEmpty ? nil : Preferences.httpsUser,
            httpsToken: try? Keychain.text(.httpsToken),
            knownHosts: Places.path(Places.knownHosts),
            authorName: author?.name,
            authorEmail: author?.email
        )
    }

    // MARK: Private

    private func open() throws {
        try Places.prepare()
        vault = try Vault.openNative(
            storePath: Places.path(Places.store),
            dataDir: Places.path(Places.data),
            keyring: keyring,
            access: access()
        )
        stage = .open
        Task {
            await reload()
            await synchronize()
        }
    }

    private func opened() throws -> Vault {
        guard let vault else { throw VaultError.KeyLocked(detail: "the vault is locked") }
        return vault
    }

    /// Reads the key from the keychain into the keyring, still locked.
    private func loadKey() {
        guard let data = try? Keychain.read(.secretKey) else { return }
        key = (try? keyring.importSecretKeys(data: data))?.first
    }

    /// "Ada Example <ada@example.com>" → ("Ada Example", "ada@example.com").
    nonisolated static func author(of userId: String) -> (name: String, email: String) {
        guard let open = userId.lastIndex(of: "<"), let close = userId.lastIndex(of: ">"), open < close else {
            return (userId, "")
        }
        let name = userId[..<open].trimmingCharacters(in: .whitespaces)
        let email = String(userId[userId.index(after: open)..<close])
        return (name.isEmpty ? email : name, email)
    }

    nonisolated static var now: UInt64 {
        UInt64(max(0, Date.now.timeIntervalSince1970))
    }

    /// Runs `work` off the main thread. `@concurrent` is what moves it there.
    @concurrent
    nonisolated static func background<T: Sendable>(_ work: @Sendable () throws -> T) async throws -> T {
        try work()
    }
}

/// What the sync is doing right now.
enum SyncActivity: Equatable {
    case idle
    case syncing
    case failed(VaultError)

    static func == (lhs: Self, rhs: Self) -> Bool {
        switch (lhs, rhs) {
        case (.idle, .idle), (.syncing, .syncing): true
        case let (.failed(left), .failed(right)): left.localizedDescription == right.localizedDescription
        default: false
        }
    }
}

enum UnlockError: Error {
    /// Face ID is on, but the keychain lost the passphrase (new faces).
    case noSavedPassphrase
}
