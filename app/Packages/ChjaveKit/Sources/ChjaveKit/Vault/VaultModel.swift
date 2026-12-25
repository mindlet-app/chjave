import ChjaveCore
import Foundation
import Observation

/// The password store, as the screens see it, on the Mac and on the iPhone.
///
/// It owns the `Vault`, the Rust object behind the bridge, and is the only
/// place that talks to it. Every call into Rust runs off the main thread:
/// decrypting can wait for a passphrase, syncing for the network.
///
/// By itself it opens the store of `pass`, with the `gpg` and `git` programs.
/// An app that opens it another way, or keeps it locked, says so in
/// `openVault()`.
///
/// What it knows is read in steps, from the quickest to the slowest:
/// `refresh()` reads the names and starts no program; `catchUp()` also asks
/// Git where each repository stands; `reload()` also asks GnuPG about the
/// keys. A change needs the first, a screen that opens the second, and only
/// what touches the keys the third.
@MainActor
@Observable
open class VaultModel {
    // MARK: What is known

    /// Every entry, the most used first.
    public private(set) var entries: [Entry] = []
    /// False until the store was read once, so nothing flashes at launch.
    public private(set) var isLoaded = false
    /// Why the store could not be opened or read.
    public private(set) var failure: VaultError?
    /// Folders with their own `.gpg-id`, and how many keys it lists. "" is
    /// the root of the store.
    public private(set) var keyCounts: [String: Int] = [:]
    /// The store itself, then its spaces by name: the folders with their own
    /// repository, shared with other people.
    public private(set) var spaces: [Space] = []
    /// For each shared space, the keys it holds that ask for something.
    public private(set) var spaceKeys: [String: SpaceKeys] = [:]
    /// The spaces the person has on another device and not here.
    public private(set) var absentSpaces: [String] = []
    /// Goes up when the names changed, and each time everything was read
    /// again: what shows more, such as who can read a folder, follows it.
    public private(set) var revision = 0

    public internal(set) var isSyncing = false
    /// How the last sync of each space went, by folder.
    var activities: [String: SyncActivity] = [:]
    /// The last sync that brought changes made elsewhere.
    public internal(set) var news: SyncNews?
    /// Something changed while a sync ran: one more round sends it.
    @ObservationIgnored var syncAgain = false

    @ObservationIgnored private(set) var vault: Vault?
    /// Two readings may end in the other order: the older one is dropped.
    @ObservationIgnored private var readings = (asked: 0, shown: 0)

    public init() {}

    // MARK: Opening

    /// Opens the store. `$PASSWORD_STORE_DIR`, else `~/.password-store`.
    open func openVault() throws -> Vault {
        try Vault.open(storePath: nil, dataDir: nil)
    }

    /// The store, opened at the first call.
    public final func opened() throws -> Vault {
        if let vault { return vault }
        return try reopen()
    }

    /// Opens it again: the way in changed.
    @discardableResult
    public final func reopen() throws -> Vault {
        let vault = try openVault()
        self.vault = vault
        return vault
    }

    /// Forgets the store and all that is known of it.
    public final func close() {
        vault = nil
        entries = []
        keyCounts = [:]
        spaces = []
        spaceKeys = [:]
        absentSpaces = []
        activities = [:]
        news = nil
        failure = nil
        isLoaded = false
    }

    /// Works on the open store, off the main thread.
    public final func withVault<Result: Sendable>(
        _ work: @escaping @Sendable (Vault) throws -> Result
    ) async throws -> Result {
        let vault = try opened()
        return try await offMain { try work(vault) }
    }

    // MARK: Reading

    /// Reads the names again. Starts no program and decrypts nothing.
    public final func refresh() async {
        if await readNames() { revision += 1 }
    }

    /// True when something changed.
    private func readNames() async -> Bool {
        defer { if !isLoaded { isLoaded = true } }
        readings.asked += 1
        let reading = readings.asked
        do {
            let vault = try opened()
            let (entries, lists) = try await offMain { (try vault.entries(), (try? vault.sharedFolders()) ?? []) }
            guard self.vault === vault, reading > readings.shown else { return false }
            readings.shown = reading
            if failure != nil { failure = nil }
            return show(
                entries, Dictionary(lists.map { ($0.folder, Int($0.keys)) }, uniquingKeysWith: { first, _ in first }))
        } catch {
            guard reading > readings.shown else { return false }
            readings.shown = reading
            failure = error as? VaultError
            return show([], [:])
        }
    }

    /// Sets only what changed: each property set draws again what reads it.
    private func show(_ fresh: [Entry], _ counts: [String: Int]) -> Bool {
        let arranged = arrange(fresh)
        let isNew = arranged != entries || counts != keyCounts
        if arranged != entries { entries = arranged }
        if counts != keyCounts { keyCounts = counts }
        return isNew
    }

    /// The order entries are shown in. The core gives the most used first.
    open func arrange(_ fresh: [Entry]) -> [Entry] { fresh }

    /// Reads where each repository stands. No network.
    public final func refreshSpaces() async {
        guard let vault else { return }
        let (fresh, absent) = await offMain { ((try? vault.spaces()) ?? [], (try? vault.absentSpaces()) ?? []) }
        guard self.vault === vault else { return }
        if fresh != spaces { spaces = fresh }
        if absent != absentSpaces { absentSpaces = absent }
    }

    /// Reads who asks to read a shared space, and the keys to check there.
    private func refreshSpaceKeys() async {
        guard let vault else { return }
        let folders = sharedSpaces
        let fresh = await offMain {
            Dictionary(uniqueKeysWithValues: folders.compactMap { folder in
                (try? vault.spaceKeys(folder: folder)).map { (folder, $0) }
            })
        }
        guard self.vault === vault, fresh != spaceKeys else { return }
        spaceKeys = fresh
    }

    /// For a screen that opens: the names at once, then where Git stands.
    public final func catchUp() async {
        await refresh()
        await refreshSpaces()
    }

    /// Reads everything again.
    public final func reload() async {
        _ = await readNames()
        await refreshSpaces()
        await refreshSpaceKeys()
        revision += 1
    }

    /// Decrypts an entry. The passphrase of the key may be asked for.
    open func read(_ path: String) async throws -> SecretData {
        try await withVault { try $0.read(path: path) }
    }

    /// What `folder` holds, from what is known of its entries.
    public final func overview(of folder: String) async throws -> FolderOverview {
        try await withVault { try $0.folderOverview(folder: folder) }
    }

    /// Decrypts every entry in memory and says what deserves a look.
    public final func audit() async throws -> Audit {
        try await withVault { try $0.audit() }
    }

    /// The name your changes are signed with: how a journal tells "you" from
    /// the others.
    open func author() async -> String? {
        try? await withVault { $0.author() }
    }

    // MARK: Syncing

    /// Exchanges every space with its remote: receives what it has, then sends
    /// what it lacks.
    open func synchronize() async { await exchange() }

    /// A round of the sync ended. `results` is empty when none could start.
    open func didSynchronize(_ results: [SpaceSync], with vault: Vault) {}

    /// The entry at `path`, as the list shows it.
    public final func entry(at path: String) -> Entry? { entries.first { $0.path == path } }

    // MARK: Folders

    /// Every folder by its full path, those above others and the empty spaces
    /// included.
    public final var folders: [String] {
        FolderTree.sorted(Set(entries.flatMap { FolderTree.lineage(of: $0.folder) } + sharedSpaces))
    }

    /// The entries of a folder, those of its subfolders included. "" is the
    /// store itself. A folder ends where a space begins: the space has its own
    /// block.
    public final func entries(in folder: String) -> [Entry] {
        let isInside = { (path: String) in folder.isEmpty || FolderTree.contains(folder, path) }
        let spaces = sharedSpaces.filter { isInside($0) && $0 != folder }
        return entries.filter { entry in
            isInside(entry.folder) && !spaces.contains { FolderTree.contains($0, entry.folder) }
        }
    }

    /// How many entries a folder holds, those of its subfolders included.
    public final func entryCount(in folder: String) -> Int {
        entries.count { FolderTree.contains(folder, $0.folder) }
    }

    /// True when `path` is an entry, or a folder that holds some.
    public final func holds(_ path: String) -> Bool {
        entries.contains { $0.path == path || FolderTree.contains(path, $0.folder) }
    }

    // MARK: Spaces

    /// The folders with their own repository, by name.
    public final var sharedSpaces: [String] { spaces.folders }

    /// The space a folder or an entry belongs to: "" for the store itself.
    public final func space(of path: String) -> String { spaces.space(of: path) }

    public final func status(of space: String) -> SyncStatus? { spaces.status(of: space) }

    /// True when `folder` holds a space, or is inside one: neither may hold
    /// the other.
    public final func overlapsSpace(_ folder: String) -> Bool {
        sharedSpaces.contains { FolderTree.contains($0, folder) || FolderTree.contains(folder, $0) }
    }
}
