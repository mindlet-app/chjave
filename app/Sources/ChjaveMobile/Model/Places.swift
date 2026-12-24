import Foundation

/// Where the iPhone keeps the store and what goes with it: in the app's own
/// Application Support folder, which nothing else on the phone reads.
enum Places {
    /// The app's folder: the store, the identities of the SSH servers met,
    /// the memory of what is used.
    static let base = URL.applicationSupportDirectory.appending(path: "Chjave", directoryHint: .isDirectory)

    /// The Git repository of the store, as `pass` lays it out.
    static let store = base.appending(path: "store", directoryHint: .isDirectory)

    /// The SSH servers met, as `known_hosts`.
    static let knownHosts = base.appending(path: "known_hosts")

    /// Chjave's own data: what was used, when.
    static let data = base.appending(path: "data", directoryHint: .isDirectory)

    /// True once a store was cloned here.
    static var hasStore: Bool {
        FileManager.default.fileExists(atPath: store.appending(path: ".gpg-id").path(percentEncoded: false))
    }

    /// Makes the folders. They stay in the iPhone's backups: the store is
    /// encrypted, and the key it needs is not in a backup (this device only).
    static func prepare() throws {
        try FileManager.default.createDirectory(at: data, withIntermediateDirectories: true)
    }

    /// Removes the store and everything the app wrote beside it.
    static func erase() {
        try? FileManager.default.removeItem(at: base)
    }

    static func path(_ url: URL) -> String {
        url.path(percentEncoded: false)
    }
}
