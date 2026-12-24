import Foundation

/// Where the iPhone keeps the store and what goes with it: a folder the app
/// shares with its AutoFill extension, which nothing else on the phone reads.
enum Places {
    /// The app's folder: the store, the identities of the SSH servers met,
    /// the memory of what is used. Decided once per launch.
    static let base: URL = {
        guard let shared else { return own }
        // The app moves the folder, never the extension: it cannot see it.
        return isExtension ? shared : Migration.move(own, to: shared)
    }()

    /// In the app's own container: before AutoFill, or without the group.
    private static let own = URL.applicationSupportDirectory.appending(path: "Chjave", directoryHint: .isDirectory)

    private static let shared = AppGroup.container?
        .appending(path: "Library/Application Support/Chjave", directoryHint: .isDirectory)

    private static let isExtension = Bundle.main.bundleURL.pathExtension == "appex"

    /// The Git repository of the store, as `pass` lays it out.
    static let store = base.appending(path: "store", directoryHint: .isDirectory)

    /// The SSH servers met, as `known_hosts`.
    static let knownHosts = base.appending(path: "known_hosts")

    /// Chjave's own data: what was used, when.
    static let data = base.appending(path: "data", directoryHint: .isDirectory)

    /// True once a store was cloned here.
    static var hasStore: Bool {
        FileManager.default.fileExists(atPath: path(store.appending(path: ".gpg-id")))
    }

    /// Makes the folders. They stay in the iPhone's backups: the store is
    /// encrypted, and the key it needs is not in a backup (this device only).
    static func prepare() throws {
        try FileManager.default.createDirectory(at: data, withIntermediateDirectories: true)
    }

    /// The vault opened from the shared folder: the one before the move goes.
    static func forgetOwn() {
        guard base != own, hasStore else { return }
        try? FileManager.default.removeItem(at: own)
    }

    /// Removes the store and everything the app wrote beside it.
    static func erase() {
        try? FileManager.default.removeItem(at: base)
        try? FileManager.default.removeItem(at: own)
    }

    static func path(_ url: URL) -> String {
        url.path(percentEncoded: false)
    }
}
