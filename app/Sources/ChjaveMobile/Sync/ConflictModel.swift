import ChjaveCore
import Foundation
import Observation

/// A sync stopped: this iPhone and the remote both changed the same
/// entries. An encrypted file does not merge by itself, so the person says,
/// field by field, what is true. Nothing is lost: both versions stay in the
/// history.
@MainActor
@Observable
final class ConflictModel {
    enum Side: Equatable {
        case mine, theirs
    }

    /// One line to choose on: a field of an entry, or the whole entry when
    /// one side deleted it (`field` nil).
    struct Row: Hashable {
        let path: String
        let field: Field?
    }

    /// One conflicting entry, both sides decrypted.
    struct Item: Identifiable {
        let conflict: Conflict
        let mine: SecretData?
        let theirs: SecretData?
        let base: SecretData?

        var id: String { conflict.path }
        var path: String { conflict.path }

        /// The fields to choose on; the entry itself when a side deleted it.
        var rows: [Row] {
            guard let mine, let theirs else { return [Row(path: path, field: nil)] }
            return Field.differences(mine, theirs).map { Row(path: path, field: $0) }
        }

        func secret(_ side: Side) -> SecretData? { side == .mine ? mine : theirs }
        func version(_ side: Side) -> Version? { side == .mine ? conflict.mine : conflict.theirs }
    }

    private(set) var items: [Item] = []
    private(set) var isLoading = true
    private(set) var failure: String?
    private(set) var choices: [Row: Side] = [:]
    private(set) var author: String?
    private(set) var isSaving = false

    private let vault: VaultModel

    init(vault: VaultModel) {
        self.vault = vault
    }

    func load() async {
        isLoading = true
        defer { isLoading = false }
        do {
            author = await vault.author()
            var items: [Item] = []
            for conflict in try await vault.conflicts() {
                items.append(Item(
                    conflict: conflict,
                    mine: try await read(conflict.mine),
                    theirs: try await read(conflict.theirs),
                    base: try? await read(conflict.base)
                ))
            }
            self.items = items
            choices = Self.defaults(for: items)
            failure = nil
        } catch {
            failure = describe(error)
        }
    }

    func choice(for row: Row) -> Side? { choices[row] }

    func choose(_ side: Side, for row: Row) {
        choices[row] = side
    }

    /// Each entry as chosen: no secret when the side chosen deleted it.
    func settlements() -> [Settlement] {
        items.map { item in
            if item.mine == nil || item.theirs == nil {
                let side = choices[Row(path: item.path, field: nil)] ?? .mine
                return Settlement(path: item.path, secret: item.secret(side))
            }
            guard var merged = item.mine, let theirs = item.theirs else {
                return Settlement(path: item.path, secret: nil)
            }
            for row in item.rows where choices[row] == .theirs {
                row.field?.copy(from: theirs, to: &merged)
            }
            return Settlement(path: item.path, secret: merged)
        }
    }

    /// Writes the choice in one change, then sends it.
    func save() async -> Bool {
        guard !items.isEmpty, !isSaving else { return false }
        isSaving = true
        defer { isSaving = false }
        do {
            try await vault.settle(settlements())
            return true
        } catch {
            failure = describe(error)
            return false
        }
    }

    private func read(_ version: Version?) async throws -> SecretData? {
        guard let version else { return nil }
        return try await vault.read(version)
    }

    /// A field only one side changed takes that side; for the others the
    /// latest change wins, as a guess the person checks. An entry one side
    /// deleted is kept: deleting has to be chosen.
    private static func defaults(for items: [Item]) -> [Row: Side] {
        var choices: [Row: Side] = [:]
        for item in items {
            let newer: Side = (item.conflict.theirs?.commit.date ?? 0) > (item.conflict.mine?.commit.date ?? 0) ? .theirs : .mine
            for row in item.rows {
                guard let field = row.field else {
                    choices[row] = item.mine == nil ? .theirs : .mine
                    continue
                }
                guard let base = item.base, let mine = item.mine, let theirs = item.theirs else {
                    choices[row] = newer
                    continue
                }
                let was = field.value(in: base)
                if field.value(in: mine) == was {
                    choices[row] = .theirs
                } else if field.value(in: theirs) == was {
                    choices[row] = .mine
                } else {
                    choices[row] = newer
                }
            }
        }
        return choices
    }
}
