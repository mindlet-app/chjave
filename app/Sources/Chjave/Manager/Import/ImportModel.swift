import ChjaveCore
import Foundation
import Observation

/// Coming from another password manager: what its export holds, and where
/// each account goes. Nothing is written until the person says so.
///
/// Chjave proposes a folder from the address: the same address goes to
/// the same folder, so changing one line changes the lines with the same
/// address that were not touched yet.
@MainActor
@Observable
final class ImportModel {
    /// Where a line stands.
    enum State: Equatable {
        case new
        /// An entry has this name already, in the store or in the file.
        case existing
        /// A card, a note: not an account.
        case notALogin
        /// Nothing to keep on this line.
        case unreadable
    }

    struct Line: Identifiable {
        let id: Int
        let row: ImportRow
        var name: String
        var folder: String
        var isOn: Bool
        var state: State
        /// The person chose this folder: a choice on another line leaves it.
        var folderIsChosen = false

        var path: String { folder.isEmpty ? name : "\(folder)/\(name)" }
        var username: String { row.secret.username ?? "" }
        var canImport: Bool { state == .new }
    }

    let file: URL
    let preview: ImportPreview
    private(set) var lines: [Line] = []
    private(set) var selection = 0
    private(set) var isImporting = false
    private(set) var failure: Failure?

    private let vault: VaultModel

    init(file: URL, preview: ImportPreview, vault: VaultModel, failure: Failure? = nil) {
        self.file = file
        self.failure = failure
        self.preview = preview
        self.vault = vault
        lines = preview.rows.enumerated().map { index, row in
            let problem: State? =
                switch row.problem {
                case .notALogin: .notALogin
                case .empty: .unreadable
                case nil: nil
                }
            return Line(id: index, row: row, name: row.name, folder: row.folder, isOn: false, state: problem ?? .new)
        }
        // Two accounts on the same site: the second takes its address in
        // its name, "amazon-ada".
        var taken = Set<String>()
        for index in lines.indices where lines[index].state == .new {
            if taken.contains(lines[index].path) {
                let local = lines[index].username.split(separator: "@").first.map(String.init) ?? ""
                let suffix = Self.slug(local).isEmpty ? "\(index + 1)" : Self.slug(local)
                lines[index].name += "-\(suffix)"
            }
            taken.insert(lines[index].path)
        }
        refreshStates()
        for index in lines.indices { lines[index].isOn = lines[index].canImport }
    }

    // MARK: What the file holds

    var isUnderstood: Bool { preview.format != .unknown }

    var toImport: [Line] { lines.filter { $0.isOn && $0.canImport } }
    var existingCount: Int { lines.count { $0.state == .existing } }
    var unreadableCount: Int { lines.count { $0.state == .unreadable || $0.state == .notALogin } }

    /// The folders a line can go to: those of the store, and those the
    /// file proposes. The first four answer `⌘1` to `⌘4`.
    var folders: [String] {
        let proposed = Dictionary(grouping: lines.filter(\.canImport), by: \.folder)
            .sorted { $0.value.count != $1.value.count ? $0.value.count > $1.value.count : $0.key < $1.key }
            .map(\.key)
        var all = proposed
        for folder in vault.folders where !all.contains(folder) { all.append(folder) }
        return all.filter { !$0.isEmpty }
    }

    // MARK: Choosing

    func select(_ index: Int) {
        guard lines.indices.contains(index) else { return }
        selection = index
    }

    func moveSelection(by offset: Int) {
        guard !lines.isEmpty else { return }
        selection = min(max(selection + offset, 0), lines.count - 1)
    }

    func toggle(_ index: Int? = nil) {
        let index = index ?? selection
        guard lines.indices.contains(index), lines[index].canImport else { return }
        lines[index].isOn.toggle()
    }

    /// Files a line in `folder`, and with it the lines of the same address
    /// still in the folder Chjave proposed.
    func file(_ index: Int, in folder: String) {
        guard lines.indices.contains(index) else { return }
        let username = lines[index].username
        lines[index].folder = folder
        lines[index].folderIsChosen = true
        if !username.isEmpty {
            for other in lines.indices where other != index && !lines[other].folderIsChosen && lines[other].username == username {
                lines[other].folder = folder
            }
        }
        refreshStates()
    }

    /// `⌘1` to `⌘4`: one of the first folders, for the selected line.
    func fileSelected(inFolderNumber number: Int) {
        let folders = folders
        guard folders.indices.contains(number - 1) else { return }
        file(selection, in: folders[number - 1])
    }

    /// Whether a name is free, in the store and among the lines before.
    private func refreshStates() {
        let existing = Set(vault.entries.map(\.path))
        var seen = Set<String>()
        for index in lines.indices {
            guard lines[index].state == .new || lines[index].state == .existing else { continue }
            let path = lines[index].path
            let wasNew = lines[index].state == .new
            lines[index].state = existing.contains(path) || seen.contains(path) ? .existing : .new
            if wasNew, lines[index].state == .existing { lines[index].isOn = false }
            seen.insert(path)
        }
    }

    // MARK: Writing

    /// Writes the chosen lines in one change, then sends it.
    func run() async -> ImportResult? {
        let chosen = toImport
        guard !chosen.isEmpty, !isImporting else { return nil }
        isImporting = true
        defer { isImporting = false }
        do {
            try await vault.importEntries(chosen.map { ImportEntry(path: $0.path, secret: $0.row.secret) })
            let byFolder = Dictionary(grouping: chosen, by: \.folder)
                .map { (folder: $0.key, count: $0.value.count) }
                .sorted { $0.count > $1.count }
            return ImportResult(
                file: file, total: lines.count { !$0.row.secret.password.isEmpty }, created: chosen.count, byFolder: byFolder,
                codes: chosen.count { $0.row.secret.otpUri != nil },
                skipped: lines.count - chosen.count - unreadableCount, unreadable: unreadableCount)
        } catch {
            failure = Failure(error)
            return nil
        }
    }

    private static func slug(_ text: String) -> String {
        text.lowercased().filter { $0.isLetter || $0.isNumber || $0 == "-" || $0 == "_" || $0 == "." }
    }
}

/// What an import did, for the sheet that follows.
struct ImportResult {
    let file: URL
    /// The passwords the file holds, in clear.
    let total: Int
    let created: Int
    let byFolder: [(folder: String, count: Int)]
    /// Accounts that brought their 2FA code.
    let codes: Int
    /// Left out: already there, or unticked.
    let skipped: Int
    let unreadable: Int
}
