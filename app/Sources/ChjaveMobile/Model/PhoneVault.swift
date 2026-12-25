import ChjaveCore
import ChjaveKit
import Foundation
import Observation
import UIKit

/// The vault of the iPhone: the one of the package, opened with OpenPGP and
/// Git in this process, and closed until Face ID or the passphrase.
///
/// It owns the keyring, the OpenPGP keys in memory: one for the life of the
/// app. The setup fills it, unlocking opens it, locking wipes the opened copy.
@MainActor
@Observable
final class PhoneVault: VaultModel {
    enum Stage: Equatable {
        /// No store or no key yet: the first launch.
        case setup
        /// Everything is here; the key waits for Face ID or its passphrase.
        case locked
        case open
    }

    private(set) var stage: Stage
    /// The banner after a copy.
    var notice: CopyNotice?
    /// The person's key, as imported.
    private(set) var key: KeyInfo?

    let keyring = Keyring()

    @ObservationIgnored private var leftAt: Date?
    /// The next update of the list sorts it by use again.
    @ObservationIgnored private var sortsByUse = true

    override init() {
        let isReady = Places.hasStore && Keychain.contains(.secretKey)
        stage = isReady ? .locked : .setup
        super.init()
        if isReady {
            loadKey()
            Keychain.share(.secretKey)
        }
    }

    // MARK: Opening

    override func openVault() throws -> Vault {
        guard stage == .open else { throw VaultError.KeyLocked(detail: "the vault is locked") }
        return try openStore()
    }

    /// The logins are those of now: they change with the spaces.
    private func openStore() throws -> Vault {
        try Places.prepare()
        return try Vault.openNative(
            storePath: Places.path(Places.store), dataDir: Places.path(Places.data), keyring: keyring, access: access())
    }

    private func open() throws {
        let before = stage
        stage = .open
        do {
            try reopen()
        } catch {
            stage = before
            throw error
        }
        sortsByUse = true
        Task {
            await reload()
            if !entries.isEmpty { Places.forgetOwn() }
            await synchronize()
        }
    }

    /// Face ID, then the passphrase it releases, then the key.
    func unlockWithFaceID() async throws {
        let passphrase = try await FaceID.passphrase(reason: String(localized: "Open your vault"))
        try await unlock(passphrase: passphrase)
    }

    func unlock(passphrase: String) async throws {
        // iOS started the app in the background, behind the locked screen:
        // the keychain did not give the keys then.
        if keyring.secretKeys().isEmpty { loadKey() }
        try await offMain { [keyring] in try keyring.unlock(passphrase: passphrase) }
        try open()
    }

    /// After the setup, with a key it just unlocked.
    func finishSetup() throws {
        // The keyring already holds the key, opened: importing it again
        // would replace it with a locked copy.
        key = keyring.secretKeys().first
        try open()
    }

    // MARK: Locking

    func lock() {
        keyring.lock()
        close()
        notice = nil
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
            Task {
                await refresh()
                await synchronize()
            }
        }
    }

    /// Forgets the store, the keys and the settings of this iPhone. Its access
    /// to the repositories, addresses and SSH keys or tokens, can stay for the
    /// next setup: they already know it.
    func erase(keepingAccess: Bool) {
        lock()
        keyring.clear()
        Keychain.deleteAll(keepingAccess: keepingAccess)
        Places.erase()
        Preferences.reset(keepingAccess: keepingAccess)
        key = nil
        stage = .setup
        Task { await AutoFill.forget() }
    }

    // MARK: Reading

    /// Sorted by use only when the vault opens or the app comes back: in
    /// between, an entry just opened does not jump to the top under the
    /// finger. Those the list does not show yet (created, renamed, received)
    /// come first: they are the ones in mind.
    override func arrange(_ fresh: [Entry]) -> [Entry] {
        guard !sortsByUse, !entries.isEmpty else {
            sortsByUse = fresh.isEmpty
            return fresh
        }
        let place = Dictionary(entries.enumerated().map { ($1.path, $0) }, uniquingKeysWith: { first, _ in first })
        let known = fresh.compactMap { entry in place[entry.path].map { (entry, $0) } }.sorted { $0.1 < $1.1 }
        return fresh.filter { place[$0.path] == nil } + known.map(\.0)
    }

    /// Decrypts an entry, and remembers that it was used.
    override func read(_ path: String) async throws -> SecretData {
        let secret = try await withVault { vault in
            let secret = try vault.read(path: path)
            vault.markUsed(path: path)
            return secret
        }
        // The core just learnt whether it has a two-factor code.
        Task { await refresh() }
        return secret
    }

    /// The name this iPhone signs its changes with: the one of the key, as
    /// `openNative` gives it to Git. Your changes made here carry it.
    override func author() async -> String? {
        if let key { return key.name }
        return await super.author()
    }

    // MARK: Copying

    /// Copies a field of an entry, decrypting it first.
    func copy(_ kind: CopyNotice.Kind, of path: String) async throws {
        let secret = try await read(path)
        let value =
            switch kind {
            case .password: secret.password
            case .username: secret.username ?? ""
            case .address: secret.url ?? ""
            case .code: try secret.oneTimeCode().code
            }
        guard !value.isEmpty else { throw kind == .username ? NothingToCopy.username : .field }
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

    /// Started in the app, a sync finishes even if the person leaves it: iOS
    /// gives the time a push needs.
    override func synchronize() async {
        let time = UIApplication.shared.beginBackgroundTask(withName: "sync")
        defer { UIApplication.shared.endBackgroundTask(time) }
        await super.synchronize()
    }

    override func didSynchronize(_ results: [SpaceSync], with vault: Vault) {
        let changed = results.changedEntries
        Task {
            await AutoFill.update(from: vault, changed: changed, isOpen: true)
            // It learns which entries have a two-factor code: the list says it.
            if stage == .open { await refresh() }
        }
    }

    /// While the vault is locked, in the background: receives and sends
    /// without decrypting anything. The SSH key stays readable after the
    /// first unlock of the iPhone.
    func synchronizeInBackground() async {
        if stage == .open { return await synchronize() }
        guard stage == .locked, let vault = try? openStore(),
            (try? await offMain({ try vault.syncSpaces() })) != nil
        else { return }
        await AutoFill.update(from: vault, changed: [], isOpen: false)
    }

    // MARK: The way in

    /// How the store and its spaces reach their remotes, from the keychain
    /// and the settings.
    func access() -> GitAccess {
        let sshKey = try? Keychain.text(.sshKey)
        return GitAccess(
            sshPrivateKey: sshKey,
            sshPublicKey: sshKey.flatMap { try? sshPublicKey(privateKey: $0).publicKey },
            httpsUsername: Preferences.httpsUser.isEmpty ? nil : Preferences.httpsUser,
            httpsToken: try? Keychain.text(.httpsToken),
            knownHosts: Places.path(Places.knownHosts),
            authorName: key?.name,
            authorEmail: key.map { $0.email ?? "" },
            remotes: Preferences.spaceLogins.map(\.access)
        )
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
}
