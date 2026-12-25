import ChjaveCore
import ChjaveKit
import Foundation
import Observation

/// The entry shown in the detail column: its decrypted content, and what
/// the store knows about the file around it.
@MainActor
@Observable
final class DetailModel {
    enum State: Equatable {
        case empty
        case loading
        case loaded(SecretData)
        case failed(Failure)
    }

    private(set) var entry: Entry?
    private(set) var state: State = .empty
    /// The changes of this entry, newest first. Their count is its number
    /// of versions.
    private(set) var versions: [Commit] = []
    /// The last change of the entry or of its files.
    private(set) var lastChange: Commit?
    /// The people the entry is encrypted for.
    private(set) var readers: [KeyInfo] = []
    /// The name Git gives your own changes, to write "you" in their place.
    private(set) var author: String?
    /// Shows the password in clear, for the time chosen in the settings.
    let reveal = Reveal()

    /// How to decrypt. Set by the window's model, which also checks the lock.
    @ObservationIgnored var read: @MainActor (String) async throws -> SecretData = { _ in
        throw Locked()
    }

    private let vault: VaultModel
    private let settings: SettingsModel
    private var loading: Task<Void, Never>?

    init(vault: VaultModel, settings: SettingsModel) {
        self.vault = vault
        self.settings = settings
    }

    var secret: SecretData? {
        if case .loaded(let secret) = state { secret } else { nil }
    }

    /// Shows an entry: decrypts it, then reads its history. Nil empties the
    /// column, and forgets what was decrypted.
    func show(_ entry: Entry?) {
        loading?.cancel()
        reveal.hide()
        if entry?.path != self.entry?.path {
            versions = []
            lastChange = nil
            readers = []
        }
        self.entry = entry
        guard let entry else {
            state = .empty
            return
        }
        state = .loading
        loading = Task {
            // Holding an arrow key runs through the list: only decrypt the
            // entry the selection rests on.
            try? await Task.sleep(for: .milliseconds(120))
            guard !Task.isCancelled else { return }
            do {
                let secret = try await read(entry.path)
                guard !Task.isCancelled else { return }
                state = .loaded(secret)
            } catch is Locked {
                guard !Task.isCancelled else { return }
                state = .empty
            } catch {
                guard !Task.isCancelled else { return }
                state = .failed(Failure(error))
            }
            let changes = await vault.history(limit: 500, path: entry.path)
            let readers = await vault.readers(of: entry.path)
            let author = await vault.author()
            guard !Task.isCancelled else { return }
            // A file that comes or goes is not a version of the entry.
            versions = changes.filter { !describeChange(commit: $0).isAboutFiles }
            lastChange = changes.first
            self.readers = readers
            self.author = author
        }
    }

    /// Reads the same entry again, after it was saved.
    func reload() {
        show(entry)
    }

    /// Says, in place of the content, why an action on `entry` failed.
    func fail(_ failure: Failure, for entry: Entry) {
        guard entry.path == self.entry?.path else { return }
        loading?.cancel()
        reveal.hide()
        state = .failed(failure)
    }

    /// Shows the password in clear, or masks it again.
    func toggleReveal() {
        if secret == nil { reveal.hide() } else { reveal.toggle(for: settings.revealLifetime) }
    }
}
