import ChjaveCore
import Foundation
import Observation

/// The password store, as the screens see it.
///
/// It owns the `Vault`, the Rust object behind the bridge, and is the only
/// place that talks to it. Every call into Rust runs off the main thread:
/// decrypting can wait for a passphrase, syncing for the network.
///
/// `@Observable` lets SwiftUI redraw a view when a property it reads changes.
/// `@MainActor` means every property is only touched from the main thread,
/// the one that draws.
@MainActor
@Observable
final class VaultModel {
    /// Every entry, the most used first.
    private(set) var entries: [Entry] = []
    /// False until the store was read once, so nothing flashes at launch.
    private(set) var isLoaded = false
    /// Why the store could not be opened or read.
    private(set) var failure: VaultError?

    /// The store itself, then its spaces by name: the folders with their
    /// own repository, shared with other people.
    private(set) var spaces: [Space] = []
    /// How the last sync of each space went, by folder.
    private var activities: [String: SyncActivity] = [:]
    private var isSyncing = false
    /// The last sync that brought changes made elsewhere.
    private(set) var news: SyncNews?

    /// Where the store is: `$PASSWORD_STORE_DIR`, else `~/.password-store`.
    let storePath = defaultStorePath()

    private var vault: Vault?

    // MARK: Reading

    /// Reads the list of entries again. Decrypts nothing.
    func reload() async {
        do {
            let vault = try open()
            entries = try await Self.background { try vault.entries() }
            let shared = (try? await Self.background { try vault.sharedFolders() }) ?? []
            keyCounts = Dictionary(shared.map { ($0.folder, Int($0.keys)) }, uniquingKeysWith: { first, _ in first })
            failure = nil
        } catch {
            entries = []
            keyCounts = [:]
            failure = error as? VaultError
        }
        isLoaded = true
        await refreshSyncStatus()
        await refreshSpaceKeys()
        revision += 1
    }

    /// Goes up each time the store was read again: what shows more than the
    /// entries, such as who can read a folder, follows it.
    private(set) var revision = 0
    /// For each shared space, the keys it holds that ask for something.
    private(set) var spaceKeys: [String: SpaceKeys] = [:]

    private func refreshSpaceKeys() async {
        guard let vault, !sharedSpaces.isEmpty else { return spaceKeys = [:] }
        let folders = sharedSpaces
        let keys = try? await Self.background {
            Dictionary(uniqueKeysWithValues: folders.compactMap { folder in
                (try? vault.spaceKeys(folder: folder)).map { (folder, $0) }
            })
        }
        spaceKeys = keys ?? [:]
    }

    /// Decrypts an entry. GnuPG may ask for the passphrase.
    func read(_ path: String) async throws -> SecretData {
        let vault = try open()
        return try await Self.background { try vault.read(path: path) }
    }

    /// The entries used last, newest first.
    func recents(limit: Int) -> [Entry] {
        entries
            .filter { $0.lastUsed != nil }
            .sorted { ($0.lastUsed ?? 0) > ($1.lastUsed ?? 0) }
            .prefix(limit)
            .map(\.self)
    }

    /// Folders with their own `.gpg-id`, and how many keys it lists. ""
    /// is the root of the store.
    private(set) var keyCounts: [String: Int] = [:]

    /// How many keys `folder` is encrypted for, from the nearest `.gpg-id`.
    func keyCount(of folder: String) -> Int {
        keyCounts[listFolder(of: folder)] ?? 1
    }

    /// The folder whose `.gpg-id` decides for `folder`: itself, one above
    /// it, or "" for the root.
    func listFolder(of folder: String) -> String {
        var current = folder
        while !current.isEmpty {
            if keyCounts[current] != nil { return current }
            guard let slash = current.lastIndex(of: "/") else { return "" }
            current = String(current[..<slash])
        }
        return ""
    }

    /// The entries whose readers the list of `folder` decides: those of the
    /// folder and of its subfolders without a list of their own.
    func entries(decidedBy folder: String) -> [Entry] {
        entries.filter { entry in
            guard entry.folder == folder || entry.folder.hasPrefix(folder + "/") else { return false }
            let decider = listFolder(of: entry.folder)
            return decider == folder || !decider.hasPrefix(folder + "/")
        }
    }

    /// What `folder` holds, from what is known of its entries.
    func overview(of folder: String) async throws -> FolderOverview {
        let vault = try open()
        return try await Self.background { try vault.folderOverview(folder: folder) }
    }

    /// Who can decrypt `folder`. Asks GnuPG about each key.
    func sharing(of folder: String) async throws -> FolderSharing {
        let vault = try open()
        return try await Self.background { try vault.sharing(folder: folder) }
    }

    /// The keys in an exported public key, without adding them to GnuPG.
    func readPublicKey(_ data: Data) async throws -> [KeyInfo] {
        let vault = try open()
        return try await Self.background { try vault.readPublicKey(data: data) }
    }

    /// Adds a person to a folder, encrypts it again, then sends it.
    func addPerson(to folder: String, key data: Data, fingerprint: String) async throws -> Int {
        let vault = try open()
        let count = try await Self.background {
            try vault.addPerson(folder: folder, data: data, fingerprint: fingerprint)
        }
        await reload()
        await synchronize()
        return Int(count)
    }

    /// Takes a person off a folder, encrypts it again, then sends it.
    func removePerson(_ recipient: String, from folder: String, toChange: [String]) async throws -> Int {
        let vault = try open()
        let count = try await Self.background {
            try vault.removePerson(folder: folder, recipient: recipient, toChange: toChange)
        }
        await reload()
        await synchronize()
        return Int(count)
    }

    /// The folders whose own list has more than one key.
    var sharedFolders: [String] {
        keyCounts.filter { !$0.key.isEmpty && $0.value > 1 }.map(\.key).sorted()
    }

    var folders: [String] {
        Array(Set(entries.map(\.folder).filter { !$0.isEmpty })).sorted()
    }

    /// Who an entry is, or would be, encrypted for.
    func recipients(of path: String) -> [String] {
        (try? vault?.recipients(path: path)) ?? []
    }

    /// The same, with the names GnuPG knows for those keys.
    func readers(of path: String) async -> [KeyInfo] {
        guard let vault else { return [] }
        return (try? await Self.background { try vault.readers(path: path) }) ?? []
    }

    /// The name Git signs your changes with: how a journal tells "you"
    /// from the others.
    func author() async -> String? {
        guard let vault else { return nil }
        return try? await Self.background { vault.author() }
    }

    // MARK: Writing

    /// Notes that an entry was just used, so it comes first next time.
    func markUsed(_ path: String) async {
        guard let vault else { return }
        entries = (try? await Self.background {
            vault.markUsed(path: path)
            return try vault.entries()
        }) ?? entries
    }

    /// Pins an entry, or takes the pin away: on this Mac only.
    func setFavorite(_ path: String, _ isFavorite: Bool) async {
        guard let vault else { return }
        entries = (try? await Self.background {
            vault.setFavorite(path: path, favorite: isFavorite)
            return try vault.entries()
        }) ?? entries
    }

    func add(_ path: String, _ secret: SecretData) async throws {
        let vault = try open()
        try await Self.background { try vault.add(path: path, secret: secret) }
        await changed()
    }

    /// Saves an entry and, with `newPath`, gives it another name or moves it
    /// to another folder. Both steps run before the sync starts.
    func update(_ path: String, _ secret: SecretData, movingTo newPath: String? = nil) async throws {
        let vault = try open()
        do {
            try await Self.background {
                try vault.update(path: path, secret: secret)
                if let newPath { try vault.rename(from: path, to: newPath) }
            }
        } catch {
            // The content may be saved even if the move failed: show it.
            await changed()
            throw error
        }
        await changed()
    }

    /// Gives an entry another name or folder, as `pass mv`: one commit,
    /// then sent. Encrypted again when the new folder has other keys.
    func move(_ path: String, to newPath: String) async throws {
        let vault = try open()
        try await Self.background { try vault.rename(from: path, to: newPath) }
        await changed()
    }

    /// Gives a folder another name or place, with all it holds: one
    /// commit, then sent. Returns how many entries moved.
    func moveFolder(_ folder: String, to newFolder: String) async throws -> Int {
        let vault = try open()
        let count = try await Self.background { try vault.renameFolder(from: folder, to: newFolder) }
        await changed()
        return Int(count)
    }

    func remove(_ path: String) async throws {
        let vault = try open()
        try await Self.background { try vault.remove(path: path) }
        await changed()
    }

    /// After any change: show it, then send it. Sending is automatic.
    private func changed() async {
        await reload()
        Task { await synchronize() }
    }

    // MARK: Sync

    /// Reads the sync state from disk. No network.
    func refreshSyncStatus() async {
        guard let vault else { return }
        spaces = (try? await Self.background { try vault.spaces() }) ?? []
    }

    /// Exchanges every space with its remote: receives what it has, then
    /// sends what it lacks.
    func synchronize() async {
        guard let vault, !isSyncing, syncStatus?.upstream != nil else { return }
        isSyncing = true
        var received: [Commit] = []
        do {
            for result in try await Self.background({ try vault.syncSpaces() }) {
                activities[result.folder] = result.failure.map(SyncActivity.init) ?? .idle
                received += result.report?.received ?? []
            }
        } catch {
            activities[""] = SyncActivity(error)
        }
        isSyncing = false
        if !received.isEmpty { news = SyncNews(commits: received) }
        await reload()
    }

    /// The last changes of the store, newest first.
    func history(limit: Int, path: String? = nil) async -> [Commit] {
        guard let vault else { return [] }
        return (try? await Self.background { try vault.history(limit: UInt32(limit), path: path) }) ?? []
    }

    /// The versions of an entry, newest first, across its renames.
    func versions(of path: String) async throws -> [Version] {
        let vault = try open()
        return try await Self.background { try vault.versions(path: path) }
    }

    /// Decrypts an entry as it was in `version`. GnuPG may ask for the
    /// passphrase.
    func read(_ version: Version) async throws -> SecretData {
        let vault = try open()
        return try await Self.background { try vault.readVersion(version: version) }
    }

    /// Brings back `fields` of an old version, as a new change, then sends
    /// it. Gives the fields that really changed.
    func restore(_ path: String, from version: Version, fields: [String]) async throws -> [String] {
        let vault = try open()
        let restored = try await Self.background { try vault.restore(path: path, version: version, fields: fields) }
        if !restored.isEmpty { await changed() }
        return restored
    }

    /// Brings back a deleted entry, or a folder with all it had, then sends
    /// it. Gives the entries that are there again.
    func undelete(_ path: String) async throws -> [String] {
        let back = try await withVault { try $0.undelete(path: path) }
        if !back.isEmpty { await changed() }
        return back
    }

    /// What an export of another password manager holds. Writes nothing.
    func previewImport(_ text: String) async throws -> ImportPreview {
        let vault = try open()
        return try await Self.background { try vault.previewImport(text: text) }
    }

    /// Writes imported entries in one change, then sends it.
    func importEntries(_ entries: [ImportEntry]) async throws {
        let vault = try open()
        try await Self.background { try vault.import(entries: entries) }
        await reload()
        await synchronize()
    }

    /// Decrypts every entry in memory and says what deserves a look.
    func audit() async throws -> Audit {
        let vault = try open()
        return try await Self.background { try vault.audit() }
    }

    /// After a sync stopped on a conflict: the entries both sides changed.
    func conflicts() async throws -> [Conflict] {
        let vault = try open()
        return try await Self.background { try vault.conflicts() }
    }

    /// Writes the entries as chosen, in one change that joins both
    /// histories, then sends it.
    func settle(_ settlements: [Settlement]) async throws {
        let vault = try open()
        try await Self.background { try vault.settle(settlements: settlements) }
        activities = [:]
        await reload()
        await synchronize()
    }

    /// The changes waiting to be sent, newest first.
    func unsent() async -> [Commit] {
        guard let vault else { return [] }
        return (try? await Self.background { try vault.unsent() }) ?? []
    }

    /// Every repository as one. Nil until the store was read. `ahead` and
    /// `behind` add up; `lastSync` is the oldest: since when all is known.
    var syncStatus: SyncStatus? {
        guard var whole = spaces.first?.status else { return nil }
        for status in spaces.dropFirst().map(\.status) {
            whole.upstream = whole.upstream ?? status.upstream
            whole.ahead += status.ahead
            whole.behind += status.behind
            whole.uncommitted += status.uncommitted
        }
        whole.lastSync = spaces.map(\.status).filter { $0.upstream != nil }.compactMap(\.lastSync).min()
        return whole
    }

    /// What the sync is doing, or the worst of how it ended.
    var syncActivity: SyncActivity {
        if isSyncing { return .syncing }
        let all = spaces.map { activities[$0.folder] ?? .idle }
        return all.first { $0 == .conflict } ?? all.first { if case .failed = $0 { true } else { false } }
            ?? all.first { $0 == .offline } ?? .idle
    }

    /// The sync state in one word, for a footer or the menu bar.
    var syncBadge: SyncBadge { Self.badge(syncStatus, syncActivity) }

    /// The same for one space.
    func badge(of space: String) -> SyncBadge {
        let status = spaces.first { $0.folder == space }?.status
        return Self.badge(status, isSyncing ? .syncing : activities[space] ?? .idle)
    }

    private static func badge(_ status: SyncStatus?, _ activity: SyncActivity) -> SyncBadge {
        guard let status, status.isRepository, status.upstream != nil else { return .localOnly }
        let waiting = Int(status.ahead)
        switch activity {
        case .syncing: return .syncing
        case .offline: return .offline(waiting: waiting)
        case .conflict: return .conflict
        case .failed: return .failed
        case .idle: return waiting > 0 ? .toSend(waiting) : .upToDate
        }
    }

    // MARK: Plumbing

    private func open() throws -> Vault {
        if let vault { return vault }
        let vault = try Vault.open(storePath: storePath, dataDir: nil)
        self.vault = vault
        return vault
    }

    /// The same for the calls that need the open store.
    func withVault<T: Sendable>(_ work: @escaping @Sendable (Vault) throws -> T) async throws -> T {
        let vault = try open()
        return try await Self.background { try work(vault) }
    }

    /// Runs `work` off the main thread. `@concurrent` is what moves it there.
    @concurrent
    nonisolated static func background<T: Sendable>(_ work: @Sendable () throws -> T) async throws -> T {
        try work()
    }
}

/// Changes that came from the remote, made on another Mac or by someone
/// else.
struct SyncNews: Equatable {
    let commits: [Commit]
    let at = Date.now

    var received: Int { commits.count }
}

/// What the sync is doing right now.
enum SyncActivity: Equatable {
    case idle
    case syncing
    /// The last attempt could not reach the remote.
    case offline
    case conflict
    case failed(Failure)

    init(_ error: any Error) {
        switch error {
        case VaultError.Offline: self = .offline
        case VaultError.Conflict: self = .conflict
        default: self = .failed(Failure(error))
        }
    }
}

/// The sync state, reduced to what a person needs to know.
enum SyncBadge: Equatable {
    case upToDate
    case toSend(Int)
    case syncing
    case offline(waiting: Int)
    case conflict
    case failed
    /// The store has no remote: it lives on this Mac only.
    case localOnly
}
