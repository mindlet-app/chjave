import ChjaveCore
import Foundation

/// Writing. Every change is one commit, sent at once; without network it
/// waits here, and the next sync sends it.
extension VaultModel {
    // MARK: Known on this device only

    /// Notes that an entry was just used, so it comes first next time.
    public final func markUsed(_ path: String) async {
        try? await withVault { $0.markUsed(path: path) }
        await refresh()
    }

    /// Pins an entry, or takes the pin away.
    public final func setFavorite(_ path: String, _ isFavorite: Bool) async {
        try? await withVault { $0.setFavorite(path: path, favorite: isFavorite) }
        await refresh()
    }

    // MARK: Entries

    /// Writes a new entry. It comes first in the list: it is the one in mind.
    public final func add(_ path: String, _ secret: SecretData) async throws {
        try await change {
            try $0.add(path: path, secret: secret)
            $0.markUsed(path: path)
        }
    }

    /// Saves an entry and, with `newPath`, gives it another name or moves it
    /// to another folder. The content first: when the move cannot be done,
    /// what was typed is saved all the same.
    public final func update(_ path: String, _ secret: SecretData, movingTo newPath: String? = nil) async throws {
        if let newPath, newPath != path, entry(at: newPath) != nil { throw VaultError.EntryExists(path: newPath) }
        do {
            try await change {
                try $0.update(path: path, secret: secret)
                if let newPath, newPath != path { try $0.rename(from: path, to: newPath) }
            }
        } catch {
            await changed()
            throw error
        }
    }

    /// Gives an entry another name or folder, as `pass mv`. Encrypted again
    /// when the new folder has other keys.
    public final func move(_ path: String, to newPath: String) async throws {
        try await change { try $0.rename(from: path, to: newPath) }
    }

    /// Gives a folder another name or place, with all it holds. Returns how
    /// many entries moved.
    @discardableResult
    public final func moveFolder(_ folder: String, to newFolder: String) async throws -> Int {
        Int(try await change { try $0.renameFolder(from: folder, to: newFolder) })
    }

    public final func remove(_ path: String) async throws {
        try await change { try $0.remove(path: path) }
    }

    /// Brings back a deleted entry, or a folder with all it had. Gives the
    /// entries that are there again.
    @discardableResult
    public final func undelete(_ path: String) async throws -> [String] {
        try await change { try $0.undelete(path: path) }
    }

    /// Brings back `fields` of an old version, as a new change. Gives the
    /// names of those that really changed.
    @discardableResult
    public final func restore(_ path: String, from version: Version, fields: [EntryField]) async throws -> [String] {
        try await change { try $0.restore(path: path, version: version, fields: fields.map(\.rawValue)) }
    }

    // MARK: Files kept with an entry

    /// Their names, their sizes and who added them. Decrypts nothing.
    public final func files(of path: String) async throws -> [EntryFile] {
        try await withVault { try $0.files(path: path) }
    }

    public final func addFiles(_ files: [FileToAdd], to path: String) async throws {
        try await change { try $0.addFiles(path: path, files: files) }
    }

    /// Writes a file in clear, for this person only.
    public final func saveFile(_ name: String, of path: String, to destination: URL, overwrite: Bool) async throws {
        let destination = destination.path(percentEncoded: false)
        try await withVault { try $0.saveFile(path: path, name: name, destination: destination, overwrite: overwrite) }
    }

    public final func renameFile(_ name: String, of path: String, to newName: String) async throws {
        try await change { try $0.renameFile(path: path, from: name, to: newName) }
    }

    public final func removeFile(_ name: String, of path: String) async throws {
        try await change { try $0.removeFile(path: path, name: name) }
    }

    /// Brings back a file that was deleted from an entry.
    public final func undeleteFile(_ name: String, of path: String) async throws {
        try await change { try $0.undeleteFile(path: path, name: name) }
    }

    // MARK: Import

    /// What an export of another password manager holds. Writes nothing.
    public final func previewImport(_ text: String) async throws -> ImportPreview {
        try await withVault { try $0.previewImport(text: text) }
    }

    /// Writes imported entries in one change.
    public final func importEntries(_ entries: [ImportEntry]) async throws {
        try await change { try $0.import(entries: entries) }
    }

    // MARK: After a change

    /// Writes, shows it, then sends it without waiting.
    private func change<Result: Sendable>(
        _ work: @escaping @Sendable (Vault) throws -> Result
    ) async throws -> Result {
        let result = try await withVault(work)
        await changed()
        return result
    }

    /// Shows what changed, and starts to send it.
    public final func changed() async {
        await refresh()
        Task { await synchronize() }
    }
}
