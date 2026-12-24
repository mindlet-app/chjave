import ChjaveCore
import Foundation

/// The files kept with an entry: a contract, a `.p8` key, recovery codes.
extension VaultModel {
    /// Their names, their sizes and who added them. Decrypts nothing.
    func files(of path: String) async throws -> [EntryFile] {
        try await withVault { try $0.files(path: path) }
    }

    func addFiles(_ files: [FileToAdd], to path: String) async throws {
        try await withVault { try $0.addFiles(path: path, files: files) }
        await filesChanged()
    }

    /// Writes a file in clear, for this person only.
    func saveFile(_ name: String, of path: String, to destination: URL, overwrite: Bool) async throws {
        let destination = destination.path(percentEncoded: false)
        try await withVault { try $0.saveFile(path: path, name: name, destination: destination, overwrite: overwrite) }
    }

    func renameFile(_ name: String, of path: String, to newName: String) async throws {
        try await withVault { try $0.renameFile(path: path, from: name, to: newName) }
        await filesChanged()
    }

    func removeFile(_ name: String, of path: String) async throws {
        try await withVault { try $0.removeFile(path: path, name: name) }
        await filesChanged()
    }

    /// Brings back a file that was deleted from an entry.
    func undeleteFile(_ name: String, of path: String) async throws {
        try await withVault { try $0.undeleteFile(path: path, name: name) }
        await filesChanged()
    }

    private func filesChanged() async {
        await reload()
        Task { await synchronize() }
    }
}
