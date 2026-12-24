import ChjaveCore
import Foundation
import Observation

/// The history of the store, read as a journal: one line per change, said
/// as a sentence, grouped by day.
@MainActor
@Observable
final class JournalModel {
    struct Line: Identifiable, Equatable {
        let commit: Commit
        /// What the commit did, as the core understands its message.
        let change: Change
        /// True for a change made on this Mac, by you.
        let isMine: Bool
        /// True while the remote does not have it yet.
        let isPending: Bool
        /// True when there is no remote to send it to.
        var staysHere = false

        var id: String { commit.id }
        /// What the list goes by. A change just sent moves to another group:
        /// it is drawn anew there, not kept with its old label.
        var rowId: String { (isPending ? "waiting " : "") + commit.id }
        /// "Camille changed the password of societe/ovh".
        var sentence: String { ChangeSentence.text(of: commit, change: change, isMine: isMine) }
        var date: Date { Date(timeIntervalSince1970: TimeInterval(commit.date)) }
    }

    struct Day: Identifiable, Equatable {
        /// Midnight of that day.
        let date: Date
        let lines: [Line]

        var id: Date { date }
    }

    /// The changes waiting to be sent, newest first.
    private(set) var pending: [Line] = []
    /// What was sent and received, newest day first.
    private(set) var days: [Day] = []
    /// The id of the selected line.
    private(set) var selection: String?

    private let vault: VaultModel

    init(vault: VaultModel) {
        self.vault = vault
    }

    var lines: [Line] { pending + days.flatMap(\.lines) }

    var selectedLine: Line? { lines.first { $0.id == selection } }

    func select(_ id: String) {
        selection = id
        restoreFailure = nil
    }

    /// What the selected line says was deleted, when it is still not there:
    /// it can come back.
    var deleted: String? {
        guard let change = selectedLine?.change, change.kind == .removed, !change.path.isEmpty else { return nil }
        let isThere = vault.entries.contains { $0.path == change.path || $0.path.hasPrefix(change.path + "/") }
        return isThere ? nil : change.path
    }

    /// True while something comes back.
    private(set) var isRestoring = false
    /// Why the last one did not.
    private(set) var restoreFailure: Failure?

    func undelete(_ path: String) async -> [String]? {
        isRestoring = true
        restoreFailure = nil
        defer { isRestoring = false }
        do {
            return try await vault.undelete(path)
        } catch {
            restoreFailure = Failure(error)
            return nil
        }
    }

    func moveSelection(by offset: Int) {
        let lines = lines
        guard !lines.isEmpty else { return }
        let current = lines.firstIndex { $0.id == selection } ?? (offset > 0 ? -1 : lines.count)
        selection = lines[min(max(current + offset, 0), lines.count - 1)].id
    }

    /// Reads the history again. No network. `fromTheTop` selects the newest
    /// line, as when the view opens; otherwise the selection stays put.
    func refresh(fromTheTop: Bool = false) async {
        let author = await vault.author()
        let unsent = await vault.unsent()
        let history = await vault.history(limit: 200)
        let waiting = Set(unsent.map(\.id))

        let all = history.map { commit in
            Line(
                commit: commit, change: describeChange(commit: commit), isMine: commit.author == author,
                isPending: waiting.contains(commit.id), staysHere: vault.badge(of: commit.space) == .localOnly)
        }
        // A space says itself that it was opened or joined: the store has
        // the same thing to say, once is enough.
        .filter { !($0.commit.space.isEmpty && [.opened, .joined].contains($0.change.kind)) }
        pending = all.filter(\.isPending)
        let calendar = Calendar.current
        let sent = Dictionary(grouping: all.filter { !$0.isPending }) { calendar.startOfDay(for: $0.date) }
        days = sent.keys.sorted(by: >).map { Day(date: $0, lines: sent[$0] ?? []) }

        if fromTheTop || selectedLine == nil { selection = lines.first?.id }
    }
}
