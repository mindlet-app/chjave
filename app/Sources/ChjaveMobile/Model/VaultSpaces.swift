import ChjaveCore
import Foundation

/// How this iPhone reaches the repository of one space. GitHub takes a
/// deploy key on one repository only, so each space has its own: the secret
/// half is in the keychain, under this identifier.
struct SpaceLogin: Codable, Equatable {
    let id: UUID
    /// As it is written in the repository.
    let url: String
    /// The login that goes with a token, for an `https://` address.
    var user: String?

    var access: RemoteAccess {
        let key = try? Keychain.text(.spaceKey(id))
        return RemoteAccess(
            url: url,
            sshPrivateKey: key,
            sshPublicKey: publicKey,
            httpsUsername: user,
            httpsToken: try? Keychain.text(.spaceToken(id))
        )
    }

    /// What to add to the repository, for an address over SSH.
    var publicKey: String? {
        guard let key = try? Keychain.text(.spaceKey(id)) else { return nil }
        return try? sshPublicKey(privateKey: key).publicKey
    }

    func forget() {
        Keychain.delete(.spaceKey(id))
        Keychain.delete(.spaceToken(id))
    }
}

extension Preferences {
    static var spaceLogins: [SpaceLogin] {
        get {
            UserDefaults.standard.data(forKey: spaceLoginsKey)
                .flatMap { try? JSONDecoder().decode([SpaceLogin].self, from: $0) } ?? []
        }
        set { UserDefaults.standard.set(try? JSONEncoder().encode(newValue), forKey: spaceLoginsKey) }
    }
}

/// The spaces of the vault: the folders shared through their own repository.
extension VaultModel {
    // MARK: Reading

    /// The folders with their own repository, sorted.
    var sharedSpaces: [String] {
        spaces.map(\.folder).filter { !$0.isEmpty }
    }

    /// The space a folder belongs to, "" for the store itself.
    func space(of folder: String) -> String {
        sharedSpaces.first { FolderTree.contains($0, folder) } ?? ""
    }

    func status(of space: String) -> SyncStatus? {
        spaces.first { $0.folder == space }?.status
    }

    /// The key to read aloud, in a space that waits for it to be checked.
    func waitingKey(in space: String) -> KeyInfo? {
        spaceKeys[space]?.yoursWaiting
    }

    /// How the repository of a space is reached.
    func login(of space: String) -> SpaceLogin? {
        guard let url = status(of: space)?.remoteUrl else { return nil }
        // The core leaves out who signs in: "ssh://host/x" for
        // "ssh://git@host/x".
        return Preferences.spaceLogins.first { login in
            login.url == url || login.url.replacing(/:\/\/[^\/]*@/, with: "://") == url
        }
    }

    /// Who can decrypt a folder.
    func sharing(of folder: String) async throws -> FolderSharing {
        let vault = try opened()
        return try await Self.background { try vault.sharing(folder: folder) }
    }

    /// The entries whose readers the list of a space decides.
    func entryCount(in space: String) -> Int {
        entries.count { FolderTree.contains(space, $0.folder) }
    }

    // MARK: Sync

    /// What the sync of one space is doing, or how it ended.
    func activity(of space: String) -> SyncActivity {
        isSyncing ? .syncing : activities[space] ?? .idle
    }

    /// The same for every space: the worst of them.
    var syncActivity: SyncActivity {
        if isSyncing { return .syncing }
        let all = spaces.map { activities[$0.folder] ?? .idle }
        return all.first { $0 == .failed(.Conflict) }
            ?? all.first { $0 != .idle && $0 != .failed(.Offline) }
            ?? all.first { $0 != .idle } ?? .idle
    }

    var hasConflict: Bool { syncActivity == .failed(.Conflict) }

    /// Every repository as one: `ahead` adds up, `lastSync` is the oldest,
    /// since when all is known.
    var syncStatus: SyncStatus? {
        guard var whole = spaces.first?.status else { return nil }
        for status in spaces.dropFirst().map(\.status) {
            whole.ahead += status.ahead
            whole.behind += status.behind
        }
        whole.lastSync = spaces.map(\.status).filter { $0.upstream != nil }.compactMap(\.lastSync).min()
        return whole
    }

    // MARK: Joining and leaving

    /// Brings the shared folder at `url` under the name `folder`, and leaves
    /// your public key in it: that is how you ask to read it. `secret` is
    /// the private SSH key made for this space, or a token.
    func joinSpace(at url: String, as folder: String, user: String?, secret: Keychain.SpaceSecret) async throws {
        // The store first: another device may already have this space.
        await synchronize()
        let login = SpaceLogin(id: UUID(), url: url, user: user)
        do {
            switch secret {
            case .sshKey(let key): try Keychain.save(key, as: .spaceKey(login.id))
            case .token(let token): try Keychain.save(token, as: .spaceToken(login.id))
            case .none: break
            }
            Preferences.spaceLogins.append(login)
            try reopen()
            let vault = try opened()
            try await alone { try await Self.background { try vault.joinSpace(url: url, folder: folder) } }
        } catch {
            forget(login)
            throw error
        }
        Keychain.delete(.newSpaceKey)
        await reload()
        // Sends the key: the others see the request.
        await synchronize()
    }

    /// Takes a space off this iPhone, once its repository said it has
    /// everything. `anyway` does not ask it: the repository is gone, or no
    /// longer lets this person in.
    func leaveSpace(_ folder: String, anyway: Bool) async throws {
        let vault = try opened()
        let login = login(of: folder)
        try await alone {
            try await Self.background {
                anyway ? try vault.dropSpace(folder: folder) : try vault.leaveSpace(folder: folder)
            }
        }
        if let login { forget(login) }
        await didChange()
    }

    private func forget(_ login: SpaceLogin) {
        Preferences.spaceLogins.removeAll { $0.id == login.id }
        login.forget()
        try? reopen()
    }

    // MARK: Its people

    /// Keeps the key of someone, once its fingerprint was read aloud. Who
    /// asked to read the space then can: it is encrypted again for them.
    /// Returns how many entries were.
    func addPerson(_ offer: KeyOffer, to folder: String) async throws -> Int {
        let vault = try opened()
        let fingerprint = offer.key.fingerprint
        let count = try await Self.background {
            try vault.addPerson(folder: folder, data: offer.data, fingerprint: fingerprint)
        }
        // For the next launch: the keyring lives as long as the app.
        try Keychain.save(keyring.publicKeyText(fingerprint: fingerprint), as: .person(fingerprint))
        await didChange()
        return Int(count)
    }
}

extension Keychain {
    /// What opens the repository of a space.
    enum SpaceSecret {
        case sshKey(String)
        case token(String)
        /// A repository anyone can read.
        case none
    }
}
