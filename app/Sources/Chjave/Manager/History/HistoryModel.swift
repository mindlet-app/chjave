import ChjaveCore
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
    /// The name Git gives your own changes, to write "you" in their place.
    private(set) var author: String?
    /// Until when the old password shows in clear.
    private(set) var revealedUntil: Date?

    /// The fields ticked in the restore sheet.
    var fieldsToRestore: Set<String> = []
    var isRestoring = false
    var restoreFailure: Failure?

    private let vault: VaultModel
    private let settings: SettingsModel
    private let readCurrent: @MainActor (String) async throws -> SecretData
    private let readVersion: @MainActor (Version) async throws -> SecretData
    private var loading: Task<Void, Never>?
    private var masking: Task<Void, Never>?

    init(
        entry: Entry, current: SecretData?, vault: VaultModel, settings: SettingsModel,
        readCurrent: @escaping @MainActor (String) async throws -> SecretData,
        readVersion: @escaping @MainActor (Version) async throws -> SecretData
    ) {
        self.entry = entry
        self.current = current
        self.vault = vault
        self.settings = settings
        self.readCurrent = readCurrent
        self.readVersion = readVersion
    }

    /// Reads the list of versions, then shows the one before today: the one
    /// people come for.
    func load(selecting wanted: Int = 1) async {
        isLoading = true
        do {
            versions = try await vault.versions(of: entry.path)
            author = await vault.author()
            failure = nil
        } catch {
            versions = []
            failure = Failure(error)
        }
        isLoading = false
        if current == nil { current = try? await readCurrent(entry.path) }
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
        loading?.cancel()
        hide()
        selection = index
        state = .loading
        let version = versions[index]
        loading = Task {
            // Holding an arrow key runs through the list: only decrypt the
            // version the selection rests on.
            try? await Task.sleep(for: .milliseconds(120))
            guard !Task.isCancelled else { return }
            do {
                let secret = try await readVersion(version)
                guard !Task.isCancelled else { return }
                state = .loaded(secret)
            } catch is ManagerModel.Locked {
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

    // MARK: Comparing

    /// A field of an entry, by the name the history gives it.
    nonisolated static func value(of field: String, in secret: SecretData) -> String {
        switch field {
        case "password": secret.password
        case "username": secret.username ?? ""
        case "url": secret.url ?? ""
        case "otp": secret.otpUri ?? ""
        case "env": secret.env ?? ""
        case "expires": secret.expires ?? ""
        case "notes": secret.notes
        default: ""
        }
    }

    /// "GitHub, 6 digits", from an `otpauth://` address.
    static func otpName(_ uri: String) -> String {
        let items = URLComponents(string: uri)?.queryItems ?? []
        let issuer = items.first { $0.name == "issuer" }?.value?.nonBlank
        let digits = items.first { $0.name == "digits" }?.value.flatMap(Int.init) ?? 6
        return issuer.map { String(localized: .historyOtpNamed(issuer: $0, digits: digits)) }
            ?? String(localized: .historyOtpDigits(digits: digits))
    }

    nonisolated static let fields = ["password", "username", "url", "otp", "env", "expires", "notes"]

    /// The fields where the version looked at differs from today.
    var differences: [String] {
        guard let old = selectedSecret, let current else { return [] }
        return Self.fields.filter {
            Self.value(of: $0, in: old).trimmingCharacters(in: .whitespacesAndNewlines)
                != Self.value(of: $0, in: current).trimmingCharacters(in: .whitespacesAndNewlines)
        }
    }

    // MARK: The old password

    var isRevealed: Bool { revealedUntil != nil }

    func toggleReveal() {
        guard selectedSecret != nil, !isRevealed else {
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

    // MARK: Restoring

    /// Ready for the sheet: the password ticked when it differs, since that
    /// is what people come back for; the rest left as today.
    func prepareRestore() {
        let differences = differences
        fieldsToRestore = differences.contains("password") ? ["password"] : Set(differences.prefix(1))
        restoreFailure = nil
    }

    /// Restores the ticked fields as a new version, then shows it.
    func restore() async -> Bool {
        guard let version = selected, !fieldsToRestore.isEmpty, !isRestoring else { return false }
        isRestoring = true
        defer { isRestoring = false }
        do {
            let fields = Self.fields.filter(fieldsToRestore.contains)
            _ = try await vault.restore(entry.path, from: version, fields: fields)
            current = try? await readCurrent(entry.path)
            await load(selecting: 0)
            return true
        } catch {
            restoreFailure = Failure(error)
            return false
        }
    }
}
