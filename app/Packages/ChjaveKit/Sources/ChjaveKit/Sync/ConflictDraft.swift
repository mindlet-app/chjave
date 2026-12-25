import ChjaveCore

/// A sync stopped: this device and the remote both changed the same entries.
///
/// An encrypted file does not merge by itself, so a person says, field by
/// field, what is true. What is proposed at first is a guess they check.
/// Nothing is lost: both versions stay in the history.
public struct ConflictDraft: Equatable, Sendable {
    public enum Side: Equatable, Sendable {
        case mine, theirs
    }

    /// One line to choose on: a field of an entry, or the entry itself, when
    /// one side deleted it (`field` nil).
    public struct Line: Hashable, Sendable {
        public let path: String
        public let field: EntryField?

        public init(path: String, field: EntryField?) {
            self.path = path
            self.field = field
        }
    }

    /// One conflicting entry, both sides decrypted.
    public struct Item: Identifiable, Equatable, Sendable {
        public let conflict: Conflict
        /// Nil when that side deleted the entry.
        public let mine: SecretData?
        public let theirs: SecretData?
        /// The last version both sides knew.
        public let base: SecretData?

        public init(conflict: Conflict, mine: SecretData?, theirs: SecretData?, base: SecretData?) {
            self.conflict = conflict
            self.mine = mine
            self.theirs = theirs
            self.base = base
        }

        public var id: String { conflict.path }
        public var path: String { conflict.path }

        public var lines: [Line] {
            guard let mine, let theirs else { return [Line(path: path, field: nil)] }
            return EntryField.differences(mine, theirs).map { Line(path: path, field: $0) }
        }

        /// The fields both sides agree on, and that say something.
        public var sames: [EntryField] {
            guard let mine, let theirs else { return [] }
            return EntryField.allCases.filter {
                let value = $0.value(in: mine)
                return !value.isEmpty && value == $0.value(in: theirs)
            }
        }

        public func secret(_ side: Side) -> SecretData? { side == .mine ? mine : theirs }
        public func version(_ side: Side) -> Version? { side == .mine ? conflict.mine : conflict.theirs }

        /// The side a line starts on. A field only one side changed takes that
        /// side; for the others the latest change wins. An entry one side
        /// deleted is kept: deleting has to be chosen.
        fileprivate func guess(for line: Line) -> Side {
            guard let field = line.field, let mine, let theirs else { return mine == nil ? .theirs : .mine }
            if let base {
                let was = field.value(in: base)
                if field.value(in: mine) == was { return .theirs }
                if field.value(in: theirs) == was { return .mine }
            }
            return (conflict.theirs?.commit.date ?? 0) > (conflict.mine?.commit.date ?? 0) ? .theirs : .mine
        }
    }

    public let items: [Item]
    /// Every line to choose on, from top to bottom.
    public let lines: [Line]
    private var choices: [Line: Side]

    public init(_ items: [Item]) {
        self.items = items
        lines = items.flatMap(\.lines)
        choices = Dictionary(
            uniqueKeysWithValues: items.flatMap { item in item.lines.map { ($0, item.guess(for: $0)) } })
    }

    public func choice(for line: Line) -> Side? { choices[line] }

    public mutating func choose(_ side: Side, for line: Line) {
        guard choices[line] != nil else { return }
        choices[line] = side
    }

    /// The name of who made the other changes, as Git knows it.
    public var theirsAuthor: String? { items.lazy.compactMap { $0.conflict.theirs?.commit.author }.first }

    /// Each entry as chosen: no secret when the side chosen deleted it.
    public var settlements: [Settlement] {
        items.map { item in
            guard var merged = item.mine, let theirs = item.theirs else {
                return Settlement(path: item.path, secret: item.secret(choices[Line(path: item.path, field: nil)] ?? .mine))
            }
            for line in item.lines where choices[line] == .theirs {
                line.field?.copy(from: theirs, to: &merged)
            }
            return Settlement(path: item.path, secret: merged)
        }
    }
}
