import ChjaveCore
import Foundation
import Observation

/// Adding a space: sharing one of your folders, or joining the one someone
/// shares with you.
@MainActor
@Observable
final class AddSpaceModel {
    enum Mode: Hashable { case share, join }
    /// Where the repository lives: created on GitHub, or an address that is
    /// already there (GitLab, a server of your own).
    enum Place: Hashable { case github, address }

    var mode: Mode
    var place: Place = .github
    /// Sharing: which folder. It may not exist yet.
    var folder: String
    /// Joining: the name the folder takes here.
    var name = ""
    var owner = ""
    var repository = ""
    var address = ""
    /// Who to invite on GitHub, once the space is there.
    var login = ""
    private(set) var completionCount = 0

    /// Nil while GitHub is being asked.
    private(set) var gitHub: GitHubState?
    private(set) var invitations: [GitHubInvitation] = []
    /// The invitation to answer. Nil when an address is given instead.
    private(set) var invitation: GitHubInvitation?
    /// The address of an invitation already accepted: a second try does not
    /// accept it twice.
    private var accepted: String?

    private(set) var isWorking = false
    private(set) var failure: Failure?

    private let vault: VaultModel
    private var hasNamedRepository = false
    private var hasNamedFolder = false

    init(mode: Mode, folder: String, vault: VaultModel) {
        self.mode = mode
        self.folder = folder
        self.vault = vault
        suggestRepository()
    }

    // MARK: Sharing

    var trimmedFolder: String { folder.trimmingCharacters(in: CharacterSet(charactersIn: "/ ")) }
    var trimmedName: String { name.trimmingCharacters(in: CharacterSet(charactersIn: "/ ")) }

    /// The folder already has its own repository: it only has to be linked.
    var isSpaceAlready: Bool { vault.sharedSpaces.contains(trimmedFolder) }

    var entryCount: Int { vault.entries.count { FolderTree.contains(trimmedFolder, $0.folder) } }

    /// The folders that can become a space, for what is typed.
    var completions: [String] {
        let typed = trimmedFolder.lowercased()
        let folders = Set(vault.entries.flatMap { FolderTree.lineage(of: $0.folder) })
            .filter { folder in !vault.sharedSpaces.contains { FolderTree.contains($0, folder) } }
            .sorted { $0.localizedStandardCompare($1) == .orderedAscending }
        if folders.contains(where: { $0.lowercased() == typed }) { return [] }
        return Array(folders.filter { typed.isEmpty ? !$0.contains("/") : $0.lowercased().contains(typed) }.prefix(4))
    }

    func complete(with path: String) {
        folder = path
        completionCount += 1
    }

    /// "pass-societe" for "Société": a name GitHub accepts. Follows the
    /// folder until another one is typed.
    func suggestRepository() {
        guard !hasNamedRepository else { return }
        let plain = FolderTree.name(of: trimmedFolder).folding(options: [.diacriticInsensitive, .caseInsensitive], locale: nil)
        let words = plain.split { !$0.isASCII || !($0.isLetter || $0.isNumber) }
        repository = words.isEmpty ? "" : "pass-" + words.joined(separator: "-")
    }

    func nameRepository(_ name: String) {
        hasNamedRepository = true
        repository = name
    }

    /// True when Chjave can create the repository itself.
    var canCreate: Bool { gitHub?.account != nil }

    // MARK: Joining

    func choose(_ invitation: GitHubInvitation?) {
        guard self.invitation?.id != invitation?.id else { return }
        self.invitation = invitation
        accepted = nil
        suggestName()
    }

    /// The name of the repository, without the "pass-" Chjave puts there.
    func suggestName() {
        guard !hasNamedFolder else { return }
        let source = invitation?.repository ?? address
        var last = source.split { "/:".contains($0) }.last.map(String.init) ?? ""
        if last.hasSuffix(".git") { last.removeLast(4) }
        if last.hasPrefix("pass-") { last.removeFirst(5) }
        name = last
    }

    func nameFolder(_ name: String) {
        hasNamedFolder = true
        self.name = name
    }

    // MARK: Both

    enum Problem { case invalidName, taken, insideSpace }

    /// What is wrong with the folder typed, if anything.
    var problem: Problem? {
        let path = mode == .share ? trimmedFolder : trimmedName
        guard !path.isEmpty else { return nil }
        let isValid = path.split(separator: "/", omittingEmptySubsequences: false)
            .allSatisfy { !$0.isEmpty && !$0.hasPrefix(".") && $0 == $0.trimmingCharacters(in: .whitespaces) }
        if !isValid { return .invalidName }
        let overlaps = vault.sharedSpaces.contains { FolderTree.contains($0, path) || FolderTree.contains(path, $0) }
        if mode == .share { return overlaps && !isSpaceAlready ? .insideSpace : nil }
        if overlaps || vault.entries.contains(where: { FolderTree.contains(path, $0.folder) }) { return .taken }
        return nil
    }

    var canConfirm: Bool {
        guard !isWorking, problem == nil else { return false }
        switch mode {
        case .share:
            guard !trimmedFolder.isEmpty else { return false }
            return place == .github ? canCreate && !owner.isEmpty && repository.nonBlank != nil : address.nonBlank != nil
        case .join:
            return !trimmedName.isEmpty && (invitation != nil || address.nonBlank != nil)
        }
    }

    /// Asks GitHub who is signed in, and who invited them.
    func load() async {
        do {
            let state = try await vault.gitHubState()
            gitHub = state
            if owner.isEmpty { owner = state.account ?? "" }
            if state.account == nil { place = .address }
            guard state.account != nil else { return }
            invitations = (try? await vault.gitHubInvitations()) ?? []
            // Accepting has an effect on GitHub: only what is known to be a
            // space is chosen beforehand.
            if invitation == nil, address.isEmpty { choose(invitations.first(where: \.isSpace)) }
        } catch {
            // Offline, most likely: an address can still be given.
            gitHub = GitHubState(isInstalled: true, account: nil, owners: [])
            place = .address
        }
    }

    /// Does what the sheet says. Gives the folder of the space.
    func confirm() async -> String? {
        guard canConfirm else { return nil }
        isWorking = true
        failure = nil
        defer { isWorking = false }
        do {
            switch mode {
            case .share:
                let folder = trimmedFolder
                // Asked again after a failure, what is done stays done.
                if !isSpaceAlready { try await vault.createSpace(folder) }
                if place == .github {
                    try await vault.publishSpace(folder, owner: owner, name: repository.trimmingCharacters(in: .whitespaces))
                    if let login = login.nonBlank {
                        try await vault.gitHubInvite(login, to: owner + "/" + repository.trimmingCharacters(in: .whitespaces))
                    }
                } else {
                    try await vault.connectSpace(folder, to: address)
                }
                return folder
            case .join:
                var source = address
                if let invitation {
                    if accepted == nil { accepted = try await vault.gitHubAccept(invitation) }
                    source = accepted ?? address
                }
                try await vault.joinSpace(at: source, as: trimmedName)
                return trimmedName
            }
        } catch {
            failure = Failure(error)
            return nil
        }
    }
}

/// Opening the repository of a space to someone, by their GitHub login.
@MainActor
@Observable
final class InviteModel {
    let folder: String
    let repository: String
    var login = ""
    private(set) var isWorking = false
    private(set) var failure: Failure?

    private let vault: VaultModel

    init(folder: String, repository: String, vault: VaultModel) {
        self.folder = folder
        self.repository = repository
        self.vault = vault
    }

    var canConfirm: Bool { !isWorking && login.nonBlank != nil }

    func confirm() async -> Bool {
        guard canConfirm, let login = login.nonBlank else { return false }
        isWorking = true
        failure = nil
        defer { isWorking = false }
        do {
            try await vault.gitHubInvite(login, to: repository)
            return true
        } catch {
            failure = Failure(error)
            return false
        }
    }
}

/// Taking a space off this Mac.
@MainActor
@Observable
final class LeaveSpaceModel {
    let folder: String
    let entryCount: Int
    private(set) var isWorking = false
    private(set) var failure: Failure?
    /// The repository did not say it has everything. The person was told what
    /// that means, and may still leave.
    private(set) var canLeaveAnyway = false
    /// Chjave knows that some changes are on this Mac only. The failure says
    /// it: there is no doubt to explain.
    private(set) var isUnsent = false

    private let vault: VaultModel

    init(folder: String, vault: VaultModel) {
        self.folder = folder
        self.vault = vault
        entryCount = vault.entries.count { FolderTree.contains(folder, $0.folder) }
    }

    func confirm() async -> Bool {
        guard !isWorking else { return false }
        isWorking = true
        failure = nil
        defer { isWorking = false }
        do {
            try await vault.leaveSpace(folder, anyway: canLeaveAnyway)
            return true
        } catch {
            failure = Failure(error)
            canLeaveAnyway = true
            if case VaultError.Unsent = error { isUnsent = true } else { isUnsent = false }
            return false
        }
    }
}
