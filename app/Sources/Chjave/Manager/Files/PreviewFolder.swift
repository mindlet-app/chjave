import ChjaveCore
import Foundation

/// Where a file is written in clear while it is previewed: a folder of
/// Chjave's own, that only this person can read, that Spotlight does not
/// index and that no backup nor iCloud copies.
///
/// It is erased when the preview closes, when Chjave locks or quits, and at
/// the next launch, in case it had no time to.
enum PreviewFolder {
    private static var root: URL {
        URL(filePath: defaultDataDir(), directoryHint: .isDirectory)
            .appending(path: "preview.noindex", directoryHint: .isDirectory)
    }

    /// A place for a file named `name`, in a new folder of its own.
    static func place(for name: String) throws -> URL {
        let manager = FileManager.default
        try manager.createDirectory(at: root.deletingLastPathComponent(), withIntermediateDirectories: true)
        let owner: [FileAttributeKey: Any] = [.posixPermissions: 0o700]
        if !manager.fileExists(atPath: root.path(percentEncoded: false)) {
            try manager.createDirectory(at: root, withIntermediateDirectories: false, attributes: owner)
        }
        try manager.setAttributes(owner, ofItemAtPath: root.path(percentEncoded: false))
        var values = URLResourceValues()
        values.isExcludedFromBackup = true
        var root = root
        try root.setResourceValues(values)
        let folder = root.appending(path: UUID().uuidString, directoryHint: .isDirectory)
        try manager.createDirectory(at: folder, withIntermediateDirectories: false, attributes: owner)
        // A name the store took from elsewhere may hold what a path cannot.
        return folder.appending(path: suggestedFileName(name: name), directoryHint: .notDirectory)
    }

    /// Erases the file `place` gave, with its folder.
    static func erase(_ file: URL) {
        try? FileManager.default.removeItem(at: file.deletingLastPathComponent())
    }

    static func eraseAll() {
        try? FileManager.default.removeItem(at: root)
    }
}
