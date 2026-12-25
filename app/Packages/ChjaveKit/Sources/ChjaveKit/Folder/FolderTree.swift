import ChjaveCore
import Foundation

/// A folder of the sidebar, as one line of a tree: "indigo", two levels
/// down, in "vela/clients/indigo".
public struct FolderNode: Identifiable, Equatable, Sendable {
    /// The full path: "vela/clients/indigo".
    public let path: String
    /// Its own name: "indigo".
    public let name: String
    /// How many folders are above it.
    public let depth: Int
    /// The entries inside, those of its subfolders included.
    public let count: Int
    public let hasChildren: Bool

    public var id: String { path }
}

/// The folders of the store, which only exist as parts of entry names.
public enum FolderTree {
    /// The lines to draw, from top to bottom: a folder, then those inside it
    /// when it is open. With `top`, only what is under that folder.
    public static func lines(of entries: [Entry], open: Set<String>, under top: String = "") -> [FolderNode] {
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
            for folder in sorted(children[parent] ?? []) {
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
    public static func lineage(of folder: String) -> [String] {
        var path = ""
        return folder.split(separator: "/").map { part in
            path += (path.isEmpty ? "" : "/") + part
            return path
        }
    }

    /// In the order people read names: "projet 2" before "projet 10".
    public static func sorted(_ folders: some Sequence<String>) -> [String] {
        folders.sorted { $0.localizedStandardCompare($1) == .orderedAscending }
    }

    /// The folder above: "a/b" for "a/b/c", "" for "a".
    public static func parent(of folder: String) -> String {
        folder.lastIndex(of: "/").map { String(folder[..<$0]) } ?? ""
    }

    public static func name(of folder: String) -> String {
        folder.lastIndex(of: "/").map { String(folder[folder.index(after: $0)...]) } ?? folder
    }

    /// "a/b" and "c", as one path. A folder left empty is the store itself.
    public static func join(_ folder: String, _ name: String) -> String {
        folder.isEmpty ? name : folder + "/" + name
    }

    /// What was typed for a name or a folder, without stray slashes and
    /// spaces: "a/b" for " /a// b/".
    public static func trimmed(_ path: String) -> String {
        path.split(separator: "/").map { $0.trimmingCharacters(in: .whitespacesAndNewlines) }
            .filter { !$0.isEmpty }
            .joined(separator: "/")
    }

    /// True for a name that can be written: no empty folder on the way,
    /// nothing hidden, no space around a name.
    public static func isValid(_ path: String) -> Bool {
        path.split(separator: "/", omittingEmptySubsequences: false)
            .allSatisfy { !$0.isEmpty && !$0.hasPrefix(".") && $0 == $0.trimmingCharacters(in: .whitespaces) }
    }

    /// True for `folder` itself and for all that is under it.
    public static func contains(_ folder: String, _ other: String) -> Bool {
        other == folder || other.hasPrefix(folder + "/")
    }
}
