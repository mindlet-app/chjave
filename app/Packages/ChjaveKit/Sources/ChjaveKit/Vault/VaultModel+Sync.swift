import ChjaveCore

/// Exchanging changes with the other devices and the other people.
extension VaultModel {
    // MARK: How it goes

    /// Every repository as one. Nil until the store was read.
    public final var syncStatus: SyncStatus? { spaces.status }

    /// What the sync is doing, or the worst of how it ended.
    public final var syncActivity: SyncActivity {
        isSyncing ? .syncing : spaces.map { activities[$0.folder] ?? .idle }.worst
    }

    /// The same for one space.
    public final func activity(of space: String) -> SyncActivity {
        isSyncing ? .syncing : activities[space] ?? .idle
    }

    /// The sync state in one word, for a footer or a menu.
    public final var syncBadge: SyncBadge { SyncBadge(syncStatus, syncActivity) }

    public final func badge(of space: String) -> SyncBadge { SyncBadge(status(of: space), activity(of: space)) }

    // MARK: Going

    /// One round of the sync, after which every change made so far is sent.
    /// Asked while one runs, it runs once more: a change made in between
    /// leaves too. One space that fails does not stop the others.
    func exchange() async {
        guard vault != nil, syncStatus?.upstream != nil else { return }
        guard !isSyncing else {
            syncAgain = true
            return
        }
        isSyncing = true
        defer { isSyncing = false }
        repeat {
            syncAgain = false
            guard let vault else { return }
            var results: [SpaceSync] = []
            do {
                results = try await offMain { try vault.syncSpaces() }
                // Closed while the network answered, and maybe opened again:
                // what is known is of the vault before.
                guard self.vault === vault else {
                    syncAgain = true
                    continue
                }
                for result in results {
                    activities[result.folder] = result.failure.map { SyncActivity($0) } ?? .idle
                }
            } catch {
                activities[""] = SyncActivity(error)
            }
            let received = results.flatMap { $0.report?.received ?? [] }
            if received.isEmpty {
                await refreshSpaces()
            } else {
                await reload()
                news = SyncNews(commits: received)
            }
            didSynchronize(results, with: vault)
        } while syncAgain
    }

    /// Works on the repositories with no sync beside it: opening, joining and
    /// leaving a space change them. Then reads everything, and sends it.
    final func alone<Result: Sendable>(
        _ work: @escaping @Sendable (Vault) throws -> Result
    ) async throws -> Result {
        while isSyncing { try await Task.sleep(for: .milliseconds(50)) }
        isSyncing = true
        let result: Result
        do {
            result = try await withVault(work)
            isSyncing = false
        } catch {
            isSyncing = false
            throw error
        }
        await reload()
        return result
    }

    // MARK: Conflicts

    /// After a sync stopped on a conflict: the entries both sides changed, and
    /// what is proposed for each. `read` decrypts a version: an app that locks
    /// asks for the finger there.
    public final func conflictDraft(
        reading read: @MainActor (Version) async throws -> SecretData
    ) async throws -> ConflictDraft {
        var items: [ConflictDraft.Item] = []
        for conflict in try await withVault({ try $0.conflicts() }) {
            items.append(
                ConflictDraft.Item(
                    conflict: conflict,
                    mine: try await conflict.mine.asyncMap(read),
                    theirs: try await conflict.theirs.asyncMap(read),
                    // Not needed to choose: only to guess better.
                    base: try? await conflict.base.asyncMap(read)))
        }
        return ConflictDraft(items)
    }

    /// Writes the entries as chosen, in one change that joins both histories,
    /// then sends it.
    public final func settle(_ settlements: [Settlement]) async throws {
        try await alone { try $0.settle(settlements: settlements) }
        activities = [:]
        await synchronize()
    }

    // MARK: History

    /// The last changes of the store, or of one entry, newest first.
    public final func history(limit: Int, path: String? = nil) async -> [Commit] {
        (try? await withVault { try $0.history(limit: UInt32(limit), path: path) }) ?? []
    }

    /// The versions of an entry, newest first, across its renames.
    public final func versions(of path: String) async throws -> [Version] {
        try await withVault { try $0.versions(path: path) }
    }

    /// Decrypts an entry as it was in `version`.
    public final func read(_ version: Version) async throws -> SecretData {
        try await withVault { try $0.readVersion(version: version) }
    }

    /// The last changes, read as a journal.
    public final func journal(limit: Int = 200) async -> Journal {
        let author = await author()
        let localSpaces = Set(spaces.filter { SyncBadge($0.status, .idle) == .localOnly }.map(\.folder))
        return (try? await withVault { vault in
            Journal(
                history: (try? vault.history(limit: UInt32(limit), path: nil)) ?? [],
                unsent: Set(((try? vault.unsent()) ?? []).map(\.id)), author: author, localSpaces: localSpaces)
        }) ?? .empty
    }
}

extension Optional {
    /// `map`, for work that waits.
    func asyncMap<Result>(_ transform: (Wrapped) async throws -> Result) async rethrows -> Result? {
        guard let self else { return nil }
        return try await transform(self)
    }
}
