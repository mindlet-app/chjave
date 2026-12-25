import ChjaveCore
import ChjaveKit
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
    /// The folder it opens. It says which space a login is for once the vault
    /// was erased with its access kept.
    var folder: String?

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

extension PhoneVault {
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

    /// The login kept for a space that is not on this iPhone.
    func keptLogin(for space: String) -> SpaceLogin? {
        sharedSpaces.contains(space) ? nil : Preferences.spaceLogins.first { $0.folder == space }
    }

    // MARK: Joining and leaving

    /// Brings the shared folder at `url` under the name `folder`, and leaves
    /// your public key in it: that is how you ask to read it. `secret` is
    /// the private SSH key made for this space, or a token.
    func joinSpace(at url: String, as folder: String, user: String?, secret: Keychain.SpaceSecret) async throws {
        // The store first: another device may already have this space.
        await synchronize()
        let kept = Preferences.spaceLogins.filter { $0.url == url || $0.folder == folder }
        let login = SpaceLogin(id: UUID(), url: url, user: user, folder: folder)
        do {
            switch secret {
            case .sshKey(let key): try Keychain.save(key, as: .spaceKey(login.id))
            case .token(let token): try Keychain.save(token, as: .spaceToken(login.id))
            case .none: break
            }
            // Before the one kept for the same address: the first is used.
            Preferences.spaceLogins.insert(login, at: 0)
            try reopen()
            try await joinSpace(at: url, as: folder)
        } catch {
            forget(login)
            throw error
        }
        // Used: the next space needs another one.
        if case .sshKey(let key) = secret, key == (try? Keychain.text(.newSpaceKey)) { Keychain.delete(.newSpaceKey) }
        kept.forEach(forget)
    }

    /// Takes a space off this iPhone, and forgets how it was reached.
    func takeOff(_ space: String, anyway: Bool) async throws {
        let login = login(of: space)
        try await leaveSpace(space, anyway: anyway)
        if let login { forget(login) }
    }

    private func forget(_ login: SpaceLogin) {
        Preferences.spaceLogins.removeAll { $0.id == login.id }
        login.forget()
        // Locked meanwhile: it opens with the logins left.
        _ = try? reopen()
    }

    // MARK: Its people

    /// Keeps the key of someone, once its fingerprint was read aloud. Who
    /// asked to read the space then can: it is encrypted again for them.
    func accept(_ offer: KeyOffer, in folder: String) async throws {
        let fingerprint = offer.key.fingerprint
        _ = try await addPerson(to: folder, key: offer.data, fingerprint: fingerprint)
        // For the next launch: the keyring lives as long as the app.
        try Keychain.save(keyring.publicKeyText(fingerprint: fingerprint), as: .person(fingerprint))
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
