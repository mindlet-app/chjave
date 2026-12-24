import AuthenticationServices
import ChjaveCore

/// What iOS is told of the vault, to offer it above the keyboard: the name
/// of an entry, its site, and whether it has a code. Never a password, nor a
/// username, which only the decrypted entry has.
enum AutoFill {
    /// The person turned Chjave on in the settings of iOS.
    static func isOn() async -> Bool {
        await ASCredentialIdentityStore.shared.state().isEnabled
    }

    /// The simulator has no identity store (iOS 27.2: its service never
    /// starts) and always says off. The extension works there all the same,
    /// once the sites are learned.
    private static let isSimulator = {
        #if targetEnvironment(simulator)
        true
        #else
        false
        #endif
    }()

    /// Tells iOS the entries of now. `changed` are those someone else
    /// edited. With the keys open, those never read on this iPhone are
    /// decrypted once, to learn their site.
    @concurrent
    static func update(from vault: Vault, changed: [String], isOpen: Bool) async {
        let toLearn = Set(Preferences.toLearn).union(changed)
        if !changed.isEmpty { Preferences.toLearn = toLearn.sorted() }
        guard await isOn() || isSimulator else { return }
        if isOpen, (try? vault.learn(changed: Array(toLearn))) != nil { Preferences.toLearn = [] }
        guard let identities = try? identities(of: vault) else { return }
        try? await ASCredentialIdentityStore.shared.replaceCredentialIdentities(identities)
    }

    static func forget() async {
        try? await ASCredentialIdentityStore.shared.removeAllCredentialIdentities()
    }

    private static func identities(of vault: Vault) throws -> [any ASCredentialIdentity] {
        // The most used comes first: iOS puts the highest rank first.
        let entries = try vault.entries()
        let ranks = Dictionary(uniqueKeysWithValues: entries.enumerated().map { ($1.path, entries.count - $0) })
        return try vault.siteIdentities().flatMap { identity -> [any ASCredentialIdentity] in
            let site = ASCredentialServiceIdentifier(identifier: identity.address, type: .domain)
            let password = ASPasswordCredentialIdentity(
                serviceIdentifier: site, user: identity.path, recordIdentifier: identity.path
            )
            password.rank = ranks[identity.path] ?? 0
            guard identity.hasOtp else { return [password] }
            let code = ASOneTimeCodeCredentialIdentity(
                serviceIdentifier: site, label: identity.path, recordIdentifier: identity.path
            )
            code.rank = password.rank
            return [password, code]
        }
    }
}

extension [SpaceSync] {
    /// The entries a sync brought with another content.
    var changedEntries: [String] {
        flatMap { $0.report?.received ?? [] }
            .flatMap { describeChange(commit: $0).path.split(separator: ", ").map(String.init) }
    }
}
