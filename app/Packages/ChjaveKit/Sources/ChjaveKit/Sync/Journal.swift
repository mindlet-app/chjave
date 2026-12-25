import ChjaveCore
import Foundation

/// The history of the store, read as a journal: what waits to be sent, then
/// one line per change, grouped by day. The words are those of each app.
public struct Journal: Equatable, Sendable {
    public struct Line: Identifiable, Equatable, Sendable {
        public let commit: Commit
        /// What the commit did, as the core understands its message.
        public let change: Change
        /// True for a change made here, by the person.
        public let isMine: Bool
        /// True while the remote does not have it yet.
        public let isPending: Bool
        /// True when there is no remote to send it to.
        public let staysHere: Bool

        public init(commit: Commit, change: Change, isMine: Bool, isPending: Bool = false, staysHere: Bool = false) {
            self.commit = commit
            self.change = change
            self.isMine = isMine
            self.isPending = isPending
            self.staysHere = staysHere
        }

        public var id: String { commit.id }
        /// What a list goes by. A change just sent moves to another group: it
        /// is drawn anew there, not kept with its old label.
        public var rowId: String { (isPending ? "waiting " : "") + commit.id }
        public var date: Date { Date(unixSeconds: commit.date) }
    }

    public struct Day: Identifiable, Equatable, Sendable {
        /// Midnight of that day.
        public let date: Date
        public let lines: [Line]

        public var id: Date { date }
    }

    /// The changes waiting to be sent, newest first.
    public let pending: [Line]
    /// What was sent and received, newest day first.
    public let days: [Day]

    public static let empty = Journal(history: [], unsent: [], author: nil)

    /// `localSpaces`: the spaces with no remote, "" for the store.
    public init(
        history: [Commit], unsent: Set<String>, author: String?, localSpaces: Set<String> = [],
        calendar: Calendar = .current
    ) {
        let lines = history
            .map { commit in
                Line(
                    commit: commit, change: describeChange(commit: commit), isMine: commit.author == author,
                    isPending: unsent.contains(commit.id), staysHere: localSpaces.contains(commit.space))
            }
            // A space says itself that it was opened or joined: the store has
            // the same thing to say, once is enough.
            .filter { !($0.commit.space.isEmpty && [.opened, .joined].contains($0.change.kind)) }
        pending = lines.filter(\.isPending)
        let sent = Dictionary(grouping: lines.filter { !$0.isPending }) { calendar.startOfDay(for: $0.date) }
        days = sent.keys.sorted(by: >).map { Day(date: $0, lines: sent[$0] ?? []) }
    }

    /// From top to bottom.
    public var lines: [Line] { pending + days.flatMap(\.lines) }
}

extension Change {
    /// True when a file of the entry changed, and not the entry.
    public var isAboutFiles: Bool {
        [.fileAdded, .fileReplaced, .fileRemoved, .fileRenamed].contains(kind)
    }
}
