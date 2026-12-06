import ChjaveCore
import Foundation
import Observation

/// A sync stopped: this Mac and the remote both changed the same entries.
///
/// An encrypted file does not merge by itself, so a person says, field by
/// field, what is true. A field only one side changed is already chosen:
/// that side. Nothing is lost: both versions stay in the history.
@MainActor
@Observable
final class ConflictModel {
    enum Side: Equatable {
        case mine, theirs
    }

    /// One line to choose on: a field of an entry, or the entry itself when
    /// one side deleted it.
    struct Row: Hashable {
        let path: String
        let field: String
    }

    /// One conflicting entry, both sides decrypted.
    struct Item: Identifiable {
        let conflict: Conflict
        let mine: SecretData?
        let theirs: SecretData?
        let base: SecretData?

        var id: String { conflict.path }
        var path: String { conflict.path }

        /// The fields to choose on. One side deleted the entry: the entry
        /// itself is the only choice.
        var differences: [String] {
            guard let mine, let theirs else { return [ConflictModel.wholeEntry] }
            return HistoryModel.fields.filter {
                ConflictModel.value(of: $0, in: mine) != ConflictModel.value(of: $0, in: theirs)
            }
        }

        /// The fields both sides agree on, and that say something.
        var sames: [String] {
            guard let mine, let theirs else { return [] }
            return HistoryModel.fields.filter {
                let value = ConflictModel.value(of: $0, in: mine)
                return !value.isEmpty && value == ConflictModel.value(of: $0, in: theirs)
            }
        }

        func secret(_ side: Side) -> SecretData? { side == .mine ? mine : theirs }
        func version(_ side: Side) -> Version? { side == .mine ? conflict.mine : conflict.theirs }
    }

    /// The name of the line for an entry one side deleted.
    nonisolated static let wholeEntry = "entry"

    private(set) var items: [Item] = []
    private(set) var isLoading = true
    private(set) var failure: Failure?
    /// The side chosen for each line.
    private(set) var choices: [Row: Side] = [:]
    /// The line the arrows act on.
    private(set) var focus: Row?
    /// The name Git gives your own changes.
    private(set) var author: String?
    /// Until when the two passwords show in clear.
    private(set) var revealedUntil: Date?

    private(set) var isSaving = false
    private(set) var saveFailure: Failure?

    private let vault: VaultModel
    private let settings: SettingsModel
    private let readVersion: @MainActor (Version) async throws -> SecretData
    private var masking: Task<Void, Never>?

    init(
        vault: VaultModel, settings: SettingsModel,
        readVersion: @escaping @MainActor (Version) async throws -> SecretData
    ) {
        self.vault = vault
        self.settings = settings
        self.readVersion = readVersion
    }

    /// Reads the conflicting entries and decrypts both sides of each.
    func load() async {
        isLoading = true
        defer { isLoading = false }
        do {
            author = await vault.author()
            var items: [Item] = []
            for conflict in try await vault.conflicts() {
                items.append(
                    Item(
                        conflict: conflict,
                        mine: try await conflict.mine.asyncMap(readVersion),
                        theirs: try await conflict.theirs.asyncMap(readVersion),
                        base: try? await conflict.base.asyncMap(readVersion)))
            }
            self.items = items
            choices = Self.defaults(for: items)
            focus = rows.first
            failure = nil
        } catch is ManagerModel.Locked {
            failure = nil
        } catch {
            failure = Failure(error)
        }
    }

    /// Every line to choose on, in the order of the sheet.
    var rows: [Row] {
        items.flatMap { item in item.differences.map { Row(path: item.path, field: $0) } }
    }

    // MARK: Who

    var theirsAuthor: String? {
        items.lazy.compactMap { $0.conflict.theirs?.commit.author }.first
    }

    /// The other side is you, on another Mac.
    var theirsIsMine: Bool { theirsAuthor == nil || theirsAuthor == author }

    // MARK: Choosing

    func choice(for row: Row) -> Side? { choices[row] }

    func choose(_ side: Side, for row: Row) {
        choices[row] = side
        focus = row
    }

    /// `←` and `→`: the version of the line in focus.
    func chooseOnFocus(_ side: Side) {
        guard let focus else { return }
        choices[focus] = side
    }

    /// `↑` and `↓`: the line in focus.
    func moveFocus(by offset: Int) {
        let rows = rows
        guard !rows.isEmpty else { return }
        let index = focus.flatMap(rows.firstIndex(of:)) ?? (offset > 0 ? -1 : rows.count)
        focus = rows[min(max(index + offset, 0), rows.count - 1)]
    }

    /// A field only one side changed takes that side; for the others the
    /// latest change wins, as a guess the person checks. An entry one side
    /// deleted is kept: deleting has to be chosen.
    private static func defaults(for items: [Item]) -> [Row: Side] {
        var choices: [Row: Side] = [:]
        for item in items {
            let newer: Side =
                (item.conflict.theirs?.commit.date ?? 0) > (item.conflict.mine?.commit.date ?? 0) ? .theirs : .mine
            for field in item.differences {
                let row = Row(path: item.path, field: field)
                guard field != wholeEntry else {
                    choices[row] = item.mine == nil ? .theirs : .mine
                    continue
                }
                guard let base = item.base, let mine = item.mine, let theirs = item.theirs else {
                    choices[row] = newer
                    continue
                }
                let was = value(of: field, in: base)
                if value(of: field, in: mine) == was {
                    choices[row] = .theirs
                } else if value(of: field, in: theirs) == was {
                    choices[row] = .mine
                } else {
                    choices[row] = newer
                }
            }
        }
        return choices
    }

    // MARK: The secrets

    var isRevealed: Bool { revealedUntil != nil }

    func toggleReveal() {
        guard !isRevealed else {
            hide()
            return
        }
        let lifetime = settings.revealLifetime
        revealedUntil = .now.addingTimeInterval(lifetime)
        masking = Task { [weak self] in
            try? await Task.sleep(for: .seconds(lifetime))
            guard !Task.isCancelled else { return }
            self?.revealedUntil = nil
        }
    }

    func hide() {
        masking?.cancel()
        revealedUntil = nil
    }

    // MARK: Saving

    /// Each entry as chosen: None when the side chosen deleted it.
    func settlements() -> [Settlement] {
        items.map { item in
            if item.differences == [Self.wholeEntry] {
                let side = choices[Row(path: item.path, field: Self.wholeEntry)] ?? .mine
                return Settlement(path: item.path, secret: item.secret(side))
            }
            guard var merged = item.mine ?? item.theirs else { return Settlement(path: item.path, secret: nil) }
            if let theirs = item.theirs {
                for field in item.differences where choices[Row(path: item.path, field: field)] == .theirs {
                    Self.copy(field, from: theirs, to: &merged)
                }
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
            hide()
            return true
        } catch {
            saveFailure = Failure(error)
            return false
        }
    }

    // MARK: Fields

    /// A field, trimmed: a trailing new line is not a difference.
    nonisolated static func value(of field: String, in secret: SecretData) -> String {
        HistoryModel.value(of: field, in: secret).trimmingCharacters(in: .whitespacesAndNewlines)
    }

    private static func copy(_ field: String, from source: SecretData, to target: inout SecretData) {
        switch field {
        case "password": target.password = source.password
        case "username": target.username = source.username
        case "url": target.url = source.url
        case "otp": target.otpUri = source.otpUri
        case "env": target.env = source.env
        case "expires": target.expires = source.expires
        case "notes": target.notes = source.notes
        default: break
        }
    }
}

extension Optional {
    /// `map`, for work that waits.
    func asyncMap<T>(_ transform: (Wrapped) async throws -> T) async rethrows -> T? {
        guard let self else { return nil }
        return try await transform(self)
    }
}
