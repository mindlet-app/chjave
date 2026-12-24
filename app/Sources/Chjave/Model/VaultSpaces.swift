import ChjaveCore
import Foundation

/// The spaces of the store: folders with their own repository, so that they
/// can be shared without the rest. Same rule as the rest of the model:
/// every call into Rust runs off the main thread.
extension VaultModel {
    /// The folders with their own repository, by name.
    var sharedSpaces: [String] { spaces.dropFirst().map(\.folder) }

    /// The space a folder or an entry belongs to: "" for the store itself.
    func space(of path: String) -> String {
        sharedSpaces.first { FolderTree.contains($0, path) } ?? ""
    }

    func status(of space: String) -> SyncStatus? {
        spaces.first { $0.folder == space }?.status
    }

    /// Gives a folder its own repository. Nothing leaves this Mac yet.
    func createSpace(_ folder: String) async throws {
        try await withVault { try $0.createSpace(folder: folder) }
        await reload()
        // The store stopped following the folder: that is a change to send.
        await synchronize()
    }

    /// Links a space to an empty repository, and sends it there.
    func connectSpace(_ folder: String, to address: String) async throws {
        try await withVault { try $0.connectSpace(folder: folder, url: address) }
        await reload()
    }

    /// Creates a private repository on GitHub for a space, and sends it.
    func publishSpace(_ folder: String, owner: String, name: String) async throws {
        try await withVault { try $0.publishSpace(folder: folder, owner: owner, name: name) }
        await reload()
    }

    /// Brings a shared folder, and asks its people to read it: that request
    /// leaves with the sync.
    func joinSpace(at address: String, as folder: String) async throws {
        try await withVault { try $0.joinSpace(url: address, folder: folder) }
        await reload()
        await synchronize()
    }

    /// Takes a space off this Mac, once its repository said it has
    /// everything. `anyway` does not ask it.
    func leaveSpace(_ folder: String, anyway: Bool) async throws {
        try await withVault { anyway ? try $0.dropSpace(folder: folder) : try $0.leaveSpace(folder: folder) }
        await reload()
        await synchronize()
    }

    /// How many keys wait for you in a space: people who ask to read it, and
    /// those to check before you can write there.
    func waitingKeys(in space: String) -> Int {
        spaceKeys[space].map { $0.requests.count + $0.toCheck.count } ?? 0
    }

    // MARK: GitHub, through the `gh` program

    func gitHubState() async throws -> GitHubState {
        try await Self.background { try githubState() }
    }

    func gitHubInvitations() async throws -> [GitHubInvitation] {
        try await Self.background { try githubInvitations() }
    }

    func gitHubMembers(of repository: String) async throws -> [GitHubMember] {
        try await Self.background { try githubMembers(repository: repository) }
    }

    func gitHubInvite(_ login: String, to repository: String) async throws {
        try await Self.background { try githubInvite(repository: repository, login: login) }
    }

    func gitHubRemove(_ login: String, from repository: String) async throws {
        try await Self.background { try githubRemove(repository: repository, login: login) }
    }

    /// Accepts an invitation. Gives the address of the repository.
    func gitHubAccept(_ invitation: GitHubInvitation) async throws -> String {
        try await Self.background { try githubAccept(id: invitation.id, repository: invitation.repository) }
    }
}
