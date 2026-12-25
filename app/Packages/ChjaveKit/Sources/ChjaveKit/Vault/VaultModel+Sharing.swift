import ChjaveCore
import Foundation

/// Who reads what: the people of a folder, and the spaces, the folders with
/// their own repository.
extension VaultModel {
    // MARK: Who reads

    /// How many keys `folder` is encrypted for, from the nearest `.gpg-id`.
    public final func keyCount(of folder: String) -> Int { keyCounts[listFolder(of: folder)] ?? 1 }

    /// The folder whose `.gpg-id` decides for `folder`: itself, one above it,
    /// or "" for the root.
    public final func listFolder(of folder: String) -> String {
        FolderTree.lineage(of: folder).last { keyCounts[$0] != nil } ?? ""
    }

    /// The entries whose readers the list of `folder` decides: those of the
    /// folder and of its subfolders without a list of their own.
    public final func entries(decidedBy folder: String) -> [Entry] {
        entries.filter { FolderTree.contains(folder, $0.folder) && listFolder(of: $0.folder) == listFolder(of: folder) }
    }

    /// The folders whose own list has more than one key.
    public final var sharedFolders: [String] {
        keyCounts.filter { !$0.key.isEmpty && $0.value > 1 }.map(\.key).sorted()
    }

    /// Who can decrypt `folder`. Asks about each key.
    public final func sharing(of folder: String) async throws -> FolderSharing {
        try await withVault { try $0.sharing(folder: folder) }
    }

    /// Who an entry is, or would be, encrypted for: as written in `.gpg-id`.
    public final func recipients(of path: String) async -> [String] {
        (try? await withVault { try $0.recipients(path: path) }) ?? []
    }

    /// The same, with what is known of those keys.
    public final func readers(of path: String) async -> [KeyInfo] {
        (try? await withVault { try $0.readers(path: path) }) ?? []
    }

    // MARK: Changing it

    /// The keys in an exported public key, without keeping them.
    public final func readPublicKey(_ data: Data) async throws -> [KeyInfo] {
        try await withVault { try $0.readPublicKey(data: data) }
    }

    /// Adds a person to a folder and encrypts it again. Returns how many
    /// entries were.
    public final func addPerson(to folder: String, key data: Data, fingerprint: String) async throws -> Int {
        let count = try await alone { try $0.addPerson(folder: folder, data: data, fingerprint: fingerprint) }
        await synchronize()
        return Int(count)
    }

    /// Takes a person off a folder and encrypts it again. `toChange`: the
    /// entries whose password they still know.
    public final func removePerson(
        _ recipient: String, from folder: String, toChange: [String]
    ) async throws -> Int {
        let count = try await alone { try $0.removePerson(folder: folder, recipient: recipient, toChange: toChange) }
        await synchronize()
        return Int(count)
    }

    // MARK: Spaces

    /// Gives a folder its own repository. Nothing leaves this device yet.
    public final func createSpace(_ folder: String) async throws {
        try await alone { try $0.createSpace(folder: folder) }
        // The store stopped following the folder: that is a change to send.
        await synchronize()
    }

    /// Links a space to an empty repository, and sends it there.
    public final func connectSpace(_ folder: String, to address: String) async throws {
        try await alone { try $0.connectSpace(folder: folder, url: address) }
    }

    /// Creates a private repository on GitHub for a space, and sends it.
    public final func publishSpace(_ folder: String, owner: String, name: String) async throws {
        try await alone { try $0.publishSpace(folder: folder, owner: owner, name: name) }
    }

    /// Brings a shared folder, and asks its people to read it: that request
    /// leaves with the sync.
    public final func joinSpace(at address: String, as folder: String) async throws {
        try await alone { try $0.joinSpace(url: address, folder: folder) }
        await synchronize()
    }

    /// Takes a space off this device, once its repository said it has
    /// everything. `anyway` does not ask it: the repository is gone, or no
    /// longer lets this person in.
    public final func leaveSpace(_ folder: String, anyway: Bool) async throws {
        try await alone { anyway ? try $0.dropSpace(folder: folder) : try $0.leaveSpace(folder: folder) }
        activities[folder] = nil
        await synchronize()
    }

    /// How many keys wait for you in a space.
    public final func waitingKeys(in space: String) -> Int { spaceKeys[space]?.waiting ?? 0 }
}
