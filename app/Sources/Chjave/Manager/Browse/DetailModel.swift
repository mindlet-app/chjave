import ChjaveCore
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
    /// Until when the password shows in clear. Nil when it is masked.
    private(set) var revealedUntil: Date?

    /// How to decrypt. Set by the window's model, which also checks the lock.
    @ObservationIgnored var read: @MainActor (String) async throws -> SecretData = { _ in
        throw ManagerModel.Locked()
    }

    private let vault: VaultModel
    private let settings: SettingsModel
    private var loading: Task<Void, Never>?
    private var masking: Task<Void, Never>?

    init(vault: VaultModel, settings: SettingsModel) {
        self.vault = vault
        self.settings = settings
    }

    var secret: SecretData? {
        if case .loaded(let secret) = state { secret } else { nil }
    }

    var isRevealed: Bool { revealedUntil != nil }

    /// Shows an entry: decrypts it, then reads its history. Nil empties the
    /// column, and forgets what was decrypted.
    func show(_ entry: Entry?) {
        loading?.cancel()
        hide()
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
            } catch is ManagerModel.Locked {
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
        hide()
        state = .failed(failure)
    }

    /// Shows the password in clear for the time chosen in the settings, or
    /// masks it again.
    func toggleReveal() {
        guard secret != nil, !isRevealed else {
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

    /// The two-factor code valid at `date`, if the entry has one.
    func code(at date: Date) -> OtpCode? {
        guard let uri = secret?.otpUri?.nonBlank else { return nil }
        return try? otpCode(uri: uri, unixSeconds: UInt64(max(date.timeIntervalSince1970, 0)))
    }
}
