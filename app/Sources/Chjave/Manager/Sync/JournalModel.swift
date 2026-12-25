import ChjaveCore
import ChjaveKit
import Foundation
import Observation

/// The journal of the sync view: the line selected, and what it can put
/// back.
@MainActor
@Observable
final class JournalModel {
    private(set) var journal = Journal.empty
    /// The id of the selected line.
    private(set) var selection: String?
    /// Brings back what a line says was deleted.
    let restoring = Work()

    private let vault: VaultModel

    init(vault: VaultModel) {
        self.vault = vault
    }

    var selectedLine: Journal.Line? { journal.lines.first { $0.id == selection } }

    func select(_ id: String) {
        selection = id
        restoring.forgetError()
    }

    func moveSelection(by offset: Int) {
        let lines = journal.lines
        guard !lines.isEmpty else { return }
        let current = lines.firstIndex { $0.id == selection } ?? (offset > 0 ? -1 : lines.count)
        selection = lines[min(max(current + offset, 0), lines.count - 1)].id
    }

    /// Reads the history again. No network. `fromTheTop` selects the newest
    /// line, as when the view opens; otherwise the selection stays put.
    func refresh(fromTheTop: Bool = false) async {
        journal = await vault.journal()
        if fromTheTop || selectedLine == nil { selection = journal.lines.first?.id }
    }

    // MARK: Putting back

    /// What the selected line says was deleted, when it is still not there:
    /// it can come back.
    var deleted: String? {
        guard let change = selectedLine?.change, change.kind == .removed, !change.path.isEmpty,
            !vault.holds(change.path)
        else { return nil }
        return change.path
    }

    /// The same for a file of an entry that is there. A newer line may say
    /// that it already came back.
    var deletedFile: (path: String, name: String)? {
        guard let line = selectedLine, line.change.kind == .fileRemoved, let name = line.change.fields.first,
            vault.entry(at: line.change.path) != nil
        else { return nil }
        let isBack = journal.lines.prefix { $0.id != line.id }.contains {
            $0.change.path == line.change.path && [.fileAdded, .fileRenamed].contains($0.change.kind)
                && $0.change.fields.contains(name)
        }
        return isBack ? nil : (line.change.path, name)
    }

    var canPutBack: Bool { deleted != nil || deletedFile != nil }

    /// Gives the entries that are there again. Nil when it failed.
    func undelete(_ path: String) async -> [String]? {
        await restoring.run { try await vault.undelete(path) }
    }

    func undeleteFile(_ name: String, of path: String) async -> Bool {
        await restoring.completes { try await vault.undeleteFile(name, of: path) }
    }
}

extension Journal.Line {
    /// "Camille changed the password of vela/ovh".
    var sentence: String { ChangeSentence.text(of: commit, change: change, isMine: isMine) }
}
