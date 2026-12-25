import ChjaveCore
import ChjaveKit
import Foundation
import Observation

/// The versions of one entry, in place of the list and the detail.
///
/// Every save is a commit: nothing is ever overwritten, and any version can
/// come back. A version is decrypted only when it is looked at, and only
/// its password stays masked until asked for: the real use is "the site
/// refused the new one, I need the old one, now".
@MainActor
@Observable
final class HistoryModel {
    enum State: Equatable {
        case loading
        case loaded(SecretData)
        case failed(Failure)
    }

    let entry: Entry
    /// Newest first. The first one is the entry as it is today.
    private(set) var versions: [Version] = []
    private(set) var isLoading = true
    private(set) var failure: Failure?
    /// The index of the version looked at, in `versions`.
    private(set) var selection = 0
    /// The version looked at, decrypted.
    private(set) var state: State = .loading
    /// The entry as it is today, to compare with.
    private(set) var current: SecretData?
    /// Shows the old password in clear.
    let reveal = Reveal()

    /// The fields ticked in the restore sheet.
    var fieldsToRestore: Set<EntryField> = []
    let restoring = Work()

    /// The name Git gives your own changes, to write "you" in their place.
    private var author: String?
    private let services: Services
    private var listing: Task<Void, Never>?
    private var decrypting: Task<Void, Never>?

    init(entry: Entry, current: SecretData?, services: Services) {
        self.entry = entry
        self.current = current
        self.services = services
    }

    /// Reads the list of versions, then shows the one before today: the one
    /// people come for.
    func open() {
        listing = Task { await load(selecting: 1) }
    }

    /// The screen closed: nothing more is decrypted for it.
    func close() {
        listing?.cancel()
        decrypting?.cancel()
        reveal.hide()
    }

    private func load(selecting wanted: Int) async {
        isLoading = true
        do {
            versions = try await services.vault.versions(of: entry.path)
            author = await services.vault.author()
            failure = nil
        } catch {
            versions = []
            failure = Failure(error)
        }
        isLoading = false
        guard !Task.isCancelled else { return }
        if current == nil { current = try? await services.read(entry.path) }
        guard !Task.isCancelled else { return }
        select(min(wanted, max(versions.count - 1, 0)))
    }

    var selected: Version? {
        versions.indices.contains(selection) ? versions[selection] : nil
    }

    var selectedSecret: SecretData? {
        if case .loaded(let secret) = state { secret } else { nil }
    }

    /// "v3": the oldest is v1.
    func number(of index: Int) -> Int { versions.count - index }

    var isCurrent: Bool { selection == 0 }

    func isMine(_ version: Version) -> Bool { version.commit.author == author }

    func select(_ index: Int) {
        guard versions.indices.contains(index) else {
            state = .loading
            return
        }
        decrypting?.cancel()
        reveal.hide()
        selection = index
        state = .loading
        let version = versions[index]
        decrypting = Task {
            // Holding an arrow key runs through the list: only decrypt the
            // version the selection rests on.
            try? await Task.sleep(for: .milliseconds(120))
            guard !Task.isCancelled else { return }
            do {
                let secret = try await services.read(version)
                guard !Task.isCancelled else { return }
                state = .loaded(secret)
            } catch is Locked {
            } catch {
                guard !Task.isCancelled else { return }
                state = .failed(Failure(error))
            }
        }
    }

    func moveSelection(by offset: Int) {
        guard !versions.isEmpty else { return }
        select(min(max(selection + offset, 0), versions.count - 1))
    }

    /// The fields where the version looked at differs from today.
    var differences: [EntryField] {
        guard let old = selectedSecret, let current else { return [] }
        return EntryField.differences(old, current)
    }

    func toggleReveal() {
        if selectedSecret == nil { reveal.hide() } else { reveal.toggle(for: services.settings.revealLifetime) }
    }

    // MARK: Restoring

    /// Ready for the sheet: the password ticked when it differs, since that
    /// is what people come back for; the rest left as today.
    func prepareRestore() {
        let differences = differences
        fieldsToRestore = differences.contains(.password) ? [.password] : Set(differences.prefix(1))
        restoring.forgetError()
    }

    /// Restores the ticked fields as a new version, then shows it.
    func restore() async -> Bool {
        guard let version = selected, !fieldsToRestore.isEmpty else { return false }
        let fields = EntryField.allCases.filter(fieldsToRestore.contains)
        let isDone = await restoring.completes {
            try await services.vault.restore(entry.path, from: version, fields: fields)
            current = try? await services.read(entry.path)
        }
        if isDone { await load(selecting: 0) }
        return isDone
    }
}
