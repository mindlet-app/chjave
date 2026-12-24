import ChjaveCore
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
    private(set) var isWorking = false
    private(set) var failure: String?
    /// The folder, once joined.
    private(set) var joined: String?

    private let vault: VaultModel
    private var hasNamedFolder: Bool

    /// `name`: the name the space has on another device of the person.
    init(vault: VaultModel, name: String = "") {
        self.vault = vault
        self.name = name
        hasNamedFolder = !name.isEmpty
    }

    var isHTTPS: Bool { trimmedAddress.lowercased().hasPrefix("https://") }

    var trimmedAddress: String { address.trimmingCharacters(in: .whitespacesAndNewlines) }
    var trimmedName: String { name.trimmingCharacters(in: CharacterSet(charactersIn: "/ ")) }

    /// The name of the repository, without the "pass-" Chjave puts there.
    private func suggestName() {
        guard !hasNamedFolder else { return }
        var last = trimmedAddress.split { "/:".contains($0) }.last.map(String.init) ?? ""
        if last.hasSuffix(".git") { last.removeLast(4) }
        if last.hasPrefix("pass-") { last.removeFirst(5) }
        name = last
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
        let path = trimmedName
        guard !path.isEmpty else { return nil }
        let isValid = path.split(separator: "/", omittingEmptySubsequences: false)
            .allSatisfy { !$0.isEmpty && !$0.hasPrefix(".") && $0 == $0.trimmingCharacters(in: .whitespaces) }
        if !isValid { return .invalidName }
        let overlaps = vault.sharedSpaces.contains { FolderTree.contains($0, path) || FolderTree.contains(path, $0) }
        if overlaps || vault.entries.contains(where: { FolderTree.contains(path, $0.folder) }) { return .taken }
        return nil
    }

    var canConfirm: Bool {
        !isWorking && problem == nil && !trimmedAddress.isEmpty && !trimmedName.isEmpty
    }

    /// Makes the key of this space, or takes the one that waits: the person
    /// may have left the app to add it to the repository.
    func prepareSSHKey() {
        guard sshKey == nil else { return }
        do {
            if let waiting = try Keychain.text(.newSpaceKey) {
                sshKey = try sshPublicKey(privateKey: waiting)
            } else {
                let pair = try generateSshKey(comment: "chjave-iphone-space")
                try Keychain.save(pair.privateKey, as: .newSpaceKey)
                sshKey = try sshPublicKey(privateKey: pair.privateKey)
            }
        } catch {
            failure = describe(error)
        }
    }

    func confirm() async {
        guard canConfirm else { return }
        isWorking = true
        failure = nil
        defer { isWorking = false }
        do {
            var secret = Keychain.SpaceSecret.none
            if isHTTPS {
                if !token.isEmpty { secret = .token(token) }
            } else if let key = try Keychain.text(.newSpaceKey) {
                secret = .sshKey(key)
            }
            let folder = trimmedName
            try await vault.joinSpace(
                at: trimmedAddress, as: folder, user: isHTTPS && !user.isEmpty ? user : nil, secret: secret)
            token = ""
            joined = folder
        } catch {
            failure = switch error {
            case VaultError.AccessDenied where !isHTTPS:
                String(localized: "The repository refused this key. Add it there first, with write access.")
            case VaultError.AccessDenied:
                String(localized: "The repository refused this login or this token.")
            default:
                describe(error)
            }
        }
    }
}
