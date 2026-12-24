import ChjaveCore
import Foundation
import LocalAuthentication
import Observation
import UIKit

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
    /// The next update of the list sorts it by use again.
    private var sortsByUse = true
    /// The store itself, then its spaces by name: the folders with their
    /// own repository, shared with other people. See `VaultSpaces.swift`.
    private(set) var spaces: [Space] = []
    /// How the last sync of each space went, by folder.
    private(set) var activities: [String: SyncActivity] = [:]
    private(set) var isSyncing = false
    /// For each shared space, the keys it holds that ask for something.
    private(set) var spaceKeys: [String: SpaceKeys] = [:]
    /// The spaces the person has on another device and not here.
    private(set) var absentSpaces: [String] = []
    /// The banner after a copy.
    var notice: CopyNotice?
    /// The person's key, as imported.
    private(set) var key: KeyInfo?

    /// The OpenPGP keys of this iPhone. One for the life of the app: the
    /// setup fills it, unlocking opens it, locking wipes the opened copy.
    let keyring = Keyring()

    private var vault: Vault?
    private var leftAt: Date?
    /// A change was made while a sync ran: one more round sends it.
    private var syncAgain = false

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
        // iOS started the app in the background, behind the locked screen:
        // the keychain did not give the keys then.
        if keyring.secretKeys().isEmpty { loadKey() }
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
        spaces = []
        activities = [:]
        spaceKeys = [:]
        absentSpaces = []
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
            sortsByUse = true
            Task { await synchronize() }
        }
    }

    /// Forgets the store, the keys and the settings of this iPhone.
    func eraseEverything() {
        lock()
        keyring.clear()
        Keychain.deleteAll()
        Places.erase()
        Preferences.reset()
        key = nil
        stage = .setup
    }

    // MARK: Reading

    func reload() async {
        guard let vault else { return }
        show((try? await Self.background { try vault.entries() }) ?? [])
        await refreshSpaces()
    }

    /// Reads where each space stands, and what waits in it. No network, and
    /// nothing is decrypted.
    private func refreshSpaces() async {
        guard let vault else { return }
        spaces = (try? await Self.background { try vault.spaces() }) ?? []
        absentSpaces = (try? await Self.background { try vault.absentSpaces() }) ?? []
        let folders = sharedSpaces
        spaceKeys = (try? await Self.background {
            Dictionary(uniqueKeysWithValues: folders.compactMap { folder in
                (try? vault.spaceKeys(folder: folder)).map { (folder, $0) }
            })
        }) ?? [:]
    }

    /// Puts the entries in the list. Sorted by use only when the vault
    /// opens or the app comes back: in between, an entry just opened does
    /// not jump to the top under the finger. Those the list does not show
    /// yet (created, renamed, received) come first: they are the ones in
    /// mind.
    private func show(_ fresh: [Entry]) {
        guard !sortsByUse, !entries.isEmpty else {
            entries = fresh
            sortsByUse = false
            return
        }
        entries = Self.keepingOrder(fresh, of: entries)
    }

    nonisolated static func keepingOrder(_ fresh: [Entry], of shown: [Entry]) -> [Entry] {
        let place = Dictionary(shown.enumerated().map { ($1.path, $0) }, uniquingKeysWith: { first, _ in first })
        let new = fresh.filter { place[$0.path] == nil }
        let known = fresh
            .compactMap { entry in place[entry.path].map { (entry, $0) } }
            .sorted { $0.1 < $1.1 }
            .map(\.0)
        return new + known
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

    /// Every folder by its full path, those above others included.
    var folders: [String] {
        Set(entries.flatMap { FolderTree.lineage(of: $0.folder) } + sharedSpaces)
            .sorted { $0.localizedStandardCompare($1) == .orderedAscending }
    }

    /// The entries of a folder, those of its subfolders included. "" is the
    /// store itself. A folder ends where a space begins: the space has its
    /// own block.
    func entries(in folder: String) -> [Entry] {
        let space = space(of: folder)
        return entries.filter {
            (folder.isEmpty || FolderTree.contains(folder, $0.folder)) && self.space(of: $0.folder) == space
        }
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

    /// Works on the repositories with no sync beside it: joining and leaving
    /// a space change them.
    func alone<Result>(_ work: () async throws -> Result) async rethrows -> Result {
        while isSyncing { try? await Task.sleep(for: .milliseconds(50)) }
        isSyncing = true
        defer { isSyncing = false }
        return try await work()
    }

    /// Every space in turn receives what its remote has, then sends what it
    /// lacks. One that fails does not stop the others. Started in the app,
    /// it finishes even if the person leaves it: iOS gives the time a push
    /// needs.
    func synchronize() async {
        guard vault != nil else { return }
        guard !isSyncing else {
            syncAgain = true
            return
        }
        isSyncing = true
        let assertion = UIApplication.shared.beginBackgroundTask(withName: "sync")
        defer {
            isSyncing = false
            UIApplication.shared.endBackgroundTask(assertion)
        }
        repeat {
            syncAgain = false
            guard let vault else { return }
            var hasNews = false
            do {
                for result in try await Self.background({ try vault.syncSpaces() }) {
                    activities[result.folder] = result.failure.map(SyncActivity.failed) ?? .idle
                    if let report = result.report, !report.received.isEmpty || !report.sent.isEmpty { hasNews = true }
                }
            } catch {
                activities[""] = .failed(error as? VaultError ?? .Io(message: error.localizedDescription))
            }
            // Locked while the network answered, and maybe opened again: what
            // is known is of the vault before.
            guard self.vault === vault else {
                syncAgain = true
                continue
            }
            if hasNews || sortsByUse, let fresh = try? await Self.background({ try vault.entries() }) {
                show(fresh)
            }
            await refreshSpaces()
        } while syncAgain
    }

    /// While the vault is locked, in the background: receives and sends
    /// without decrypting anything. The SSH key stays readable after the
    /// first unlock of the iPhone.
    func synchronizeInBackground() async {
        if stage == .open {
            await synchronize()
            return
        }
        guard stage == .locked else { return }
        let access = access()
        _ = try? await Self.background { [keyring] in
            let vault = try Vault.openNative(
                storePath: Places.path(Places.store),
                dataDir: Places.path(Places.data),
                keyring: keyring,
                access: access
            )
            return try vault.syncSpaces()
        }
    }

    // MARK: Writing

    /// Every change is a commit, sent at once; without network it waits
    /// here, and the top bar says how many changes wait.
    func add(_ path: String, _ secret: SecretData) async throws {
        let vault = try opened()
        try await Self.background {
            try vault.add(path: path, secret: secret)
            // A new entry comes first in the list: it is the one in mind.
            vault.markUsed(path: path)
        }
        await didChange()
    }

    /// Writes an entry as edited: renamed or moved first when its name
    /// changed, then its content. Returns where it now is.
    func save(_ secret: SecretData, of path: String, as newPath: String) async throws {
        let vault = try opened()
        try await Self.background {
            if newPath != path { try vault.rename(from: path, to: newPath) }
            try vault.update(path: newPath, secret: secret)
        }
        await didChange()
    }

    func remove(_ path: String) async throws {
        let vault = try opened()
        try await Self.background { try vault.remove(path: path) }
        await didChange()
    }

    func contains(_ path: String) -> Bool {
        vault?.contains(path: path) ?? false
    }

    func didChange() async {
        await reload()
        Task { await synchronize() }
    }

    // MARK: History

    func versions(of path: String) async throws -> [Version] {
        let vault = try opened()
        return try await Self.background { try vault.versions(path: path) }
    }

    func read(_ version: Version) async throws -> SecretData {
        let vault = try opened()
        return try await Self.background { try vault.readVersion(version: version) }
    }

    /// Brings fields of an old version back, as a new change.
    func restore(_ fields: [String], of path: String, from version: Version) async throws {
        let vault = try opened()
        _ = try await Self.background { try vault.restore(path: path, version: version, fields: fields) }
        await didChange()
    }

    /// The name Git gives the changes of this iPhone.
    /// The name this iPhone signs its changes with: the one of the key, as
    /// `openNative` gives it to Git. Your changes made here carry it.
    func author() async -> String? {
        if let key { return Self.author(of: key.userId).name }
        guard let vault else { return nil }
        return try? await Self.background { vault.author() }
    }

    /// The last changes of the store, newest first, and those not sent yet.
    func journal(limit: UInt32 = 200) async -> (history: [Commit], unsent: Set<String>) {
        guard let vault else { return ([], []) }
        let history = (try? await Self.background { try vault.history(limit: limit, path: nil) }) ?? []
        let unsent = (try? await Self.background { try vault.unsent() }) ?? []
        return (history, Set(unsent.map(\.id)))
    }

    // MARK: Conflicts

    func conflicts() async throws -> [Conflict] {
        let vault = try opened()
        return try await Self.background { try vault.conflicts() }
    }

    /// Writes what was chosen, in one change, then sends it.
    func settle(_ settlements: [Settlement]) async throws {
        let vault = try opened()
        try await Self.background { try vault.settle(settlements: settlements) }
        activities = activities.filter { $0.value != .failed(.Conflict) }
        await didChange()
    }

    // MARK: The setup's tools

    /// How the store and its spaces reach their remotes, from the keychain
    /// and the settings.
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
            authorEmail: author?.email,
            remotes: Preferences.spaceLogins.map(\.access)
        )
    }

    // MARK: Private

    private func open() throws {
        try reopen()
        stage = .open
        sortsByUse = true
        Task {
            await reload()
            await synchronize()
        }
    }

    /// Opens the vault with the logins of now: they changed with the spaces.
    func reopen() throws {
        try Places.prepare()
        vault = try Vault.openNative(
            storePath: Places.path(Places.store),
            dataDir: Places.path(Places.data),
            keyring: keyring,
            access: access()
        )
    }

    func opened() throws -> Vault {
        guard let vault else { throw VaultError.KeyLocked(detail: "the vault is locked") }
        return vault
    }

    /// Reads the key from the keychain into the keyring, still locked.
    private func loadKey() {
        guard let data = try? Keychain.read(.secretKey) else { return }
        key = (try? keyring.importSecretKeys(data: data))?.first
        for fingerprint in Keychain.people() {
            guard let person = try? Keychain.read(.person(fingerprint)) else { continue }
            _ = try? keyring.importPublicKeys(data: person)
        }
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
