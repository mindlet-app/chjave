import Foundation

/// Moves a folder to another place without ever risking what it holds: a
/// copy, a comparison of every file, then the final name, in one step. The
/// old folder stays: it is removed later, by whoever saw the new one work.
enum Migration {
    /// Where the folder is now: `new`, or still `old` if the copy failed.
    /// The next launch then tries again.
    static func move(_ old: URL, to new: URL) -> URL {
        let files = FileManager.default
        guard !files.fileExists(atPath: path(new)), files.fileExists(atPath: path(old)) else { return new }
        // A copy interrupted halfway is under this name, never the final one.
        let arriving = new.deletingLastPathComponent()
            .appending(path: new.lastPathComponent + ".arriving", directoryHint: .isDirectory)
        do {
            if files.fileExists(atPath: path(arriving)) { try files.removeItem(at: arriving) }
            try files.createDirectory(at: new.deletingLastPathComponent(), withIntermediateDirectories: true)
            try files.copyItem(at: old, to: arriving)
            // Compares the folders inside too, and what each file holds.
            guard files.contentsEqual(atPath: path(old), andPath: path(arriving)) else {
                throw CocoaError(.fileReadCorruptFile)
            }
            try files.moveItem(at: arriving, to: new)
            return new
        } catch {
            try? files.removeItem(at: arriving)
            return old
        }
    }

    private static func path(_ url: URL) -> String {
        url.path(percentEncoded: false)
    }
}
