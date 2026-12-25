import ChjaveCore
import Foundation

@testable import ChjaveKit

extension Entry {
    /// An entry as the core lists it, before anything was decrypted.
    static func named(
        _ path: String, lastUsed: UInt64? = nil, isFavorite: Bool = false, expires: String? = nil
    ) -> Entry {
        Entry(
            path: path, folder: FolderTree.parent(of: path), name: FolderTree.name(of: path), hasOtp: nil,
            lastUsed: lastUsed, env: nil, expires: expires, site: nil, isFavorite: isFavorite)
    }
}

extension SecretData {
    static func with(
        password: String = "", username: String? = nil, url: String? = nil, notes: String = ""
    ) -> SecretData {
        SecretData(password: password, username: username, url: url, otpUri: nil, env: nil, expires: nil, notes: notes)
    }
}

extension Commit {
    static func said(
        _ message: String, id: String = UUID().uuidString, by author: String = "Ada", at date: UInt64 = 0,
        in space: String = ""
    ) -> Commit {
        Commit(space: space, id: id, author: author, date: date, message: message)
    }
}

extension Version {
    static func at(_ date: UInt64, by author: String) -> Version {
        Version(commit: .said("Edit given password for site using chjave.", by: author, at: date), path: "site")
    }
}

/// A store made of empty files, in a temporary folder. Removed with it.
/// Nothing can be decrypted there: the names are all it has.
final class StoreFolder {
    let root: URL

    init(entries: [String]) throws {
        root = FileManager.default.temporaryDirectory.appending(path: "chjavekit-\(UUID().uuidString)")
        for entry in entries { try add(entry) }
        try Data("0123456789ABCDEF\n".utf8).write(to: root.appending(path: "store/.gpg-id"))
    }

    deinit { try? FileManager.default.removeItem(at: root) }

    func add(_ entry: String) throws {
        let file = root.appending(path: "store/\(entry).gpg")
        try FileManager.default.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
        try Data().write(to: file)
    }

    func open() throws -> Vault {
        try Vault.open(
            storePath: root.appending(path: "store").path(percentEncoded: false),
            dataDir: root.appending(path: "data").path(percentEncoded: false))
    }
}
