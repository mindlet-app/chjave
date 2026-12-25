import ChjaveCore
import ChjaveKit

/// What the sheets of a space ask GitHub, through its `gh` program.
enum GitHub {
    static func state() async throws -> GitHubState {
        try await offMain { try githubState() }
    }

    static func invitations() async throws -> [GitHubInvitation] {
        try await offMain { try githubInvitations() }
    }

    static func members(of repository: String) async throws -> [GitHubMember] {
        try await offMain { try githubMembers(repository: repository) }
    }

    static func invite(_ login: String, to repository: String) async throws {
        try await offMain { try githubInvite(repository: repository, login: login) }
    }

    static func remove(_ login: String, from repository: String) async throws {
        try await offMain { try githubRemove(repository: repository, login: login) }
    }

    /// Accepts an invitation. Gives the address of the repository.
    static func accept(_ invitation: GitHubInvitation) async throws -> String {
        try await offMain { try githubAccept(id: invitation.id, repository: invitation.repository) }
    }
}
