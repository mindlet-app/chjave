import ChjaveCore

/// A folder of the sidebar, as one line of a tree: "indigo", two levels
/// down, in "mindlet/clients/indigo".
struct FolderNode: Identifiable, Equatable {
    /// The full path: "mindlet/clients/indigo".
    let path: String
    /// Its own name: "indigo".
    let name: String
    /// How many folders are above it.
    let depth: Int
    /// The entries inside, those of its subfolders included.
    let count: Int
    let hasChildren: Bool

    var id: String { path }
}

/// The folders of the store, which only exist as parts of entry names.
enum FolderTree {
    /// The lines to draw, from top to bottom: a folder, then those inside it
    /// when it is open. With `top`, only what is under that folder.
    static func lines(of entries: [Entry], open: Set<String>, under top: String = "") -> [FolderNode] {
        var counts: [String: Int] = [:]
        var children: [String: Set<String>] = [:]
        for entry in entries {
            for folder in lineage(of: entry.folder) {
                counts[folder, default: 0] += 1
                children[parent(of: folder), default: []].insert(folder)
            }
        }
        var lines: [FolderNode] = []
        func add(_ parent: String, depth: Int) {
            let folders = (children[parent] ?? []).sorted { $0.localizedStandardCompare($1) == .orderedAscending }
            for folder in folders {
                lines.append(
                    FolderNode(
                        path: folder, name: name(of: folder), depth: depth, count: counts[folder] ?? 0,
                        hasChildren: children[folder] != nil))
                if open.contains(folder) { add(folder, depth: depth + 1) }
            }
        }
        add(top, depth: 0)
        return lines
    }

    /// The folder and those above it, the highest first: "a", "a/b", "a/b/c".
    static func lineage(of folder: String) -> [String] {
        var path = ""
        return folder.split(separator: "/").map { part in
            path += (path.isEmpty ? "" : "/") + part
            return path
        }
    }

    /// The folder above: "a/b" for "a/b/c", "" for "a".
    static func parent(of folder: String) -> String {
        folder.lastIndex(of: "/").map { String(folder[..<$0]) } ?? ""
    }

    static func name(of folder: String) -> String {
        folder.lastIndex(of: "/").map { String(folder[folder.index(after: $0)...]) } ?? folder
    }

    /// True for `folder` itself and for all that is under it.
    static func contains(_ folder: String, _ other: String) -> Bool {
        other == folder || other.hasPrefix(folder + "/")
    }
}
