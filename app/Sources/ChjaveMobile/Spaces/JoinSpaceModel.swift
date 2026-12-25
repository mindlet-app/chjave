import ChjaveCore
import ChjaveKit
import Foundation
import Observation

/// Joining the folder someone shares: the address of its repository, what
/// opens it, and the name it takes here.
@MainActor
@Observable
final class JoinSpaceModel {
    var address = "" {
        didSet { suggestName() }
    }
    /// The name the folder takes on this iPhone.
    private(set) var name: String
    var user = ""
    var token = ""
    /// The SSH key made for this space: its public half, to add to the
    /// repository.
    private(set) var sshKey: SshKeyPair?
    /// The folder, once joined.
    private(set) var joined: String?

    private let work = Work()
    private let vault: PhoneVault
    private var hasNamedFolder: Bool

    /// `name`: the name the space has on another device of the person.
    init(vault: PhoneVault, name: String = "") {
        self.vault = vault
        self.name = name
        hasNamedFolder = !name.isEmpty
    }

    var isHTTPS: Bool { trimmedAddress.lowercased().hasPrefix("https://") }

    var trimmedAddress: String { address.trimmingCharacters(in: .whitespacesAndNewlines) }
    var trimmedName: String { FolderTree.trimmed(name) }
    var isWorking: Bool { work.isRunning }

    var failure: String? {
        switch work.error {
        case VaultError.Offline?:
            .unreachable
        case VaultError.AccessDenied? where isHTTPS:
            String(localized: "The repository refused this login or this token.")
        case VaultError.AccessDenied?:
            String(localized: "The repository refused this key. Add it there first, with write access.")
        default:
            work.failure
        }
    }

    private func suggestName() {
        if !hasNamedFolder { name = suggestedSpaceName(url: address) }
    }

    func nameFolder(_ name: String) {
        hasNamedFolder = true
        self.name = name
    }

    enum Problem { case invalidName, taken, alreadyHere }

    /// What is wrong with what is typed, if anything.
    var problem: Problem? {
        let remotes = vault.spaces.compactMap(\.status.remoteUrl) + Preferences.spaceLogins.map(\.url)
        if remotes.contains(trimmedAddress) { return .alreadyHere }
        let folder = trimmedName
        guard !folder.isEmpty else { return nil }
        if !isValidPath(path: folder) { return .invalidName }
        return vault.overlapsSpace(folder) || vault.holds(folder) ? .taken : nil
    }

    var canConfirm: Bool {
        !isWorking && problem == nil && !trimmedAddress.isEmpty && !trimmedName.isEmpty
    }

    /// Makes the key of this space, or takes the one that waits: the person
    /// may have left the app to add it to the repository.
    func prepareSSHKey() {
        guard sshKey == nil else { return }
        do {
            sshKey = try Keychain.sshKey(.newSpaceKey, comment: "chjave-iphone-space")
        } catch {
            work.fail(error)
        }
    }

    func confirm() async {
        guard canConfirm else { return }
        let folder = trimmedName
        let isJoined = await work.completes {
            let secret: Keychain.SpaceSecret =
                if isHTTPS { token.isEmpty ? .none : .token(token) } else { try Keychain.text(.newSpaceKey).map { .sshKey($0) } ?? .none }
            try await vault.joinSpace(at: trimmedAddress, as: folder, user: isHTTPS ? user.nonBlank : nil, secret: secret)
        }
        guard isJoined else { return }
        token = ""
        joined = folder
    }
}
