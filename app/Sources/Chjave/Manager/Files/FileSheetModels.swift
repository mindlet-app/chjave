import ChjaveCore
import Foundation
import Observation

/// Files about to join an entry: the names they get, and what to know
/// before the store keeps them for ever.
@MainActor
@Observable
final class AddFilesModel {
    struct Item: Identifiable {
        let id: Int
        let source: URL
        let size: UInt64
        let isFolder: Bool
        var name: String
        /// Takes the place of the file that has this name, or keeps both.
        var replaces = false
    }

    enum Problem {
        case folder, tooBig, invalidName, sameName
    }

    let path: String
    var items: [Item]
    /// The names of the files the entry already has.
    var taken: [String]
    var failure: Failure?
    var isWorking = false

    static let limits = fileLimits()

    init(path: String, sources: [URL], taken: [String]) {
        self.path = path
        self.taken = taken
        items = []
        for source in sources {
            let values = try? source.resourceValues(forKeys: [.fileSizeKey, .isDirectoryKey])
            let name = suggestedFileName(name: source.lastPathComponent)
            items.append(
                Item(
                    id: items.count, source: source, size: UInt64(values?.fileSize ?? 0),
                    isFolder: values?.isDirectory == true,
                    // Two files of two folders may have the same name.
                    name: freeFileName(name: name, taken: items.map(\.name))))
        }
    }

    /// The file of the entry that already has this name.
    func collision(of item: Item) -> String? {
        isFileName(name: item.name) ? takenFileName(name: item.name, taken: taken) : nil
    }

    /// The name the file gets: another one when both are kept.
    func finalName(of item: Item) -> String {
        guard collision(of: item) != nil, !item.replaces else { return item.name }
        return freeFileName(name: item.name, taken: taken + items.filter { $0.id != item.id }.map(\.name))
    }

    func problem(of item: Item) -> Problem? {
        if item.isFolder { return .folder }
        if item.size > Self.limits.limit { return .tooBig }
        if !isFileName(name: item.name) { return .invalidName }
        let before = items.prefix { $0.id != item.id }.map(finalName)
        return takenFileName(name: finalName(of: item), taken: before) == nil ? nil : .sameName
    }

    func isHeavy(_ item: Item) -> Bool { item.size >= Self.limits.warnFrom }

    func remove(_ item: Item) { items.removeAll { $0.id == item.id } }

    var canAdd: Bool { !isWorking && !items.isEmpty && items.allSatisfy { problem(of: $0) == nil } }

    var toAdd: [FileToAdd] {
        items.map {
            FileToAdd(
                source: $0.source.path(percentEncoded: false), name: finalName(of: $0),
                replace: collision(of: $0) != nil && $0.replaces)
        }
    }
}

/// Another name for a file of an entry.
@MainActor
@Observable
final class RenameFileModel {
    let path: String
    let name: String
    var newName: String
    var failure: Failure?
    var isWorking = false
    /// The names of the other files of the entry.
    private let taken: [String]

    init(path: String, name: String, taken: [String]) {
        self.path = path
        self.name = name
        self.taken = taken
        newName = name
    }

    var isValid: Bool { isFileName(name: newName) }
    var collision: String? { takenFileName(name: newName, taken: taken) }
    var canRename: Bool { !isWorking && newName != name && isValid && collision == nil }
}

/// The confirmation before a file is deleted.
@MainActor
@Observable
final class DeleteFileModel {
    let path: String
    let name: String
    var failure: Failure?
    var isWorking = false

    init(path: String, name: String) {
        self.path = path
        self.name = name
    }
}
