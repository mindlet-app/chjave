import ChjaveCore
import Foundation
import LocalAuthentication
import Security

/// The secrets of this iPhone, in its keychain.
///
/// Every item is "this device only": never synced to iCloud, never restored
/// on another phone from a backup. The passphrase of the key is behind Face
/// ID as well: the keychain itself refuses it without a face, and forgets it
/// when the enrolled faces change.
///
/// AutoFill shares the key and its passphrase, nothing else: what reaches the
/// repositories stays with the app.
enum Keychain {
    enum Item: Hashable {
        /// The private OpenPGP key, as GnuPG exports it: still protected by
        /// its passphrase.
        case secretKey
        /// The passphrase of that key, released by Face ID only.
        case passphrase
        /// The SSH key this iPhone made for itself, to reach the remote.
        case sshKey
        /// A token, for a remote reached over HTTPS.
        case httpsToken
        /// The SSH key shown for the space about to be joined. It waits here
        /// while the person adds it to the repository, even if they leave
        /// the app to do so.
        case newSpaceKey
        /// The SSH key or the token of one space: see `SpaceLogin`.
        case spaceKey(UUID)
        case spaceToken(UUID)
        /// The public key of someone, by its fingerprint, once checked with
        /// them. Nothing secret, but nobody else may change it: entries are
        /// encrypted for it.
        case person(String)

        static let people = "openpgp.person."
        /// How the accounts of what reaches the repositories begin. It
        /// decrypts nothing.
        static let access = ["ssh.", "git."]

        var account: String {
            switch self {
            case .secretKey: "openpgp.secret-key"
            case .passphrase: "openpgp.passphrase"
            case .sshKey: "ssh.private-key"
            case .httpsToken: "git.https-token"
            case .newSpaceKey: "ssh.new-space-key"
            case .spaceKey(let id): "ssh.space-key." + id.uuidString
            case .spaceToken(let id): "git.space-token." + id.uuidString
            case .person(let fingerprint): Self.people + fingerprint
            }
        }

        /// Whether AutoFill reads it too.
        var isShared: Bool {
            self == .secretKey || self == .passphrase
        }
    }

    private static let service = "app.mindlet.chjave"

    /// Stores `data` as `item`, replacing what was there.
    static func save(_ data: Data, as item: Item) throws(KeychainError) {
        delete(item)
        let status = add(data, as: item)
        guard status == errSecSuccess else { throw .status(status) }
    }

    private static func add(_ data: Data, as item: Item) -> OSStatus {
        var query = base(item)
        query[kSecValueData as String] = data
        // Without a group, an item stays with the app.
        if item.isShared, AppGroup.isAvailable {
            query[kSecAttrAccessGroup as String] = AppGroup.id
        }
        switch item {
        case .passphrase:
            var error: Unmanaged<CFError>?
            guard let access = SecAccessControlCreateWithFlags(
                nil, kSecAttrAccessibleWhenPasscodeSetThisDeviceOnly, .biometryCurrentSet, &error
            ) else {
                return errSecParam
            }
            query[kSecAttrAccessControl as String] = access
        case .sshKey, .httpsToken, .spaceKey, .spaceToken:
            // A sync may run while the iPhone is locked, after the first unlock.
            query[kSecAttrAccessible as String] = kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
        case .secretKey, .newSpaceKey, .person:
            query[kSecAttrAccessible as String] = kSecAttrAccessibleWhenUnlockedThisDeviceOnly
        }
        return SecItemAdd(query as CFDictionary, nil)
    }

    /// Hands AutoFill an item saved before it existed. `context` is one Face
    /// ID accepted, for the passphrase. The new one is there before the old
    /// one goes: a failure loses nothing, and the next time tries again.
    static func share(_ item: Item, context: LAContext? = nil) {
        guard item.isShared, AppGroup.isAvailable else { return }
        let groups = groups(of: item, context: context)
        let others = groups.filter { $0 != AppGroup.id }
        guard !others.isEmpty else { return }
        if !groups.contains(AppGroup.id) {
            guard let data = try? read(item, context: context), add(data, as: item) == errSecSuccess else { return }
        }
        for group in others {
            var query = base(item)
            query[kSecAttrAccessGroup as String] = group
            SecItemDelete(query as CFDictionary)
        }
    }

    /// Who can read `item`: the app alone, or AutoFill as well.
    private static func groups(of item: Item, context: LAContext?) -> [String] {
        var query = base(item)
        if let context {
            query[kSecUseAuthenticationContext as String] = context
        }
        query[kSecReturnAttributes as String] = true
        query[kSecMatchLimit as String] = kSecMatchLimitAll
        var result: CFTypeRef?
        guard SecItemCopyMatching(query as CFDictionary, &result) == errSecSuccess else { return [] }
        return (result as? [[String: Any]] ?? []).compactMap { $0[kSecAttrAccessGroup as String] as? String }
    }

    static func save(_ text: String, as item: Item) throws(KeychainError) {
        try save(Data(text.utf8), as: item)
    }

    /// Reads `item`. For the passphrase, `context` is a context Face ID has
    /// already accepted, so the keychain asks nothing more.
    static func read(_ item: Item, context: LAContext? = nil) throws(KeychainError) -> Data? {
        var query = base(item)
        query[kSecReturnData as String] = true
        query[kSecMatchLimit as String] = kSecMatchLimitOne
        if let context {
            query[kSecUseAuthenticationContext as String] = context
        }
        var result: CFTypeRef?
        let status = SecItemCopyMatching(query as CFDictionary, &result)
        switch status {
        case errSecSuccess: return result as? Data
        case errSecItemNotFound: return nil
        default: throw .status(status)
        }
    }

    static func text(_ item: Item, context: LAContext? = nil) throws(KeychainError) -> String? {
        try read(item, context: context).flatMap { String(data: $0, encoding: .utf8) }
    }

    /// Whether `item` is there, without asking for Face ID.
    static func contains(_ item: Item) -> Bool {
        var query = base(item)
        let context = LAContext()
        context.interactionNotAllowed = true
        query[kSecUseAuthenticationContext as String] = context
        let status = SecItemCopyMatching(query as CFDictionary, nil)
        return status == errSecSuccess || status == errSecInteractionNotAllowed
    }

    static func delete(_ item: Item) {
        SecItemDelete(base(item) as CFDictionary)
    }

    /// Forgets everything Chjave keeps here, or all but what reaches the
    /// repositories.
    static func deleteAll(keepingAccess: Bool) {
        guard keepingAccess else {
            SecItemDelete(everything as CFDictionary)
            return
        }
        for account in accounts() where !Item.access.contains(where: account.hasPrefix) {
            SecItemDelete(everything.merging([kSecAttrAccount as String: account]) { _, new in new } as CFDictionary)
        }
    }

    /// The SSH key kept as `item`: its public half, to add to a repository.
    /// Made the first time. `comment` ends its public line: on GitHub it tells
    /// this key from the others.
    static func sshKey(_ item: Item, comment: String) throws -> SshKeyPair {
        if let kept = try text(item) { return try sshPublicKey(privateKey: kept) }
        let made = try generateSshKey(comment: comment).privateKey
        try save(made, as: item)
        return try sshPublicKey(privateKey: made)
    }

    /// The people whose public key is kept here, by fingerprint.
    static func people() -> [String] {
        accounts().filter { $0.hasPrefix(Item.people) }.map { String($0.dropFirst(Item.people.count)) }
    }

    /// The names of all the items kept here.
    private static func accounts() -> [String] {
        var query = everything
        query[kSecReturnAttributes as String] = true
        query[kSecMatchLimit as String] = kSecMatchLimitAll
        var result: CFTypeRef?
        guard SecItemCopyMatching(query as CFDictionary, &result) == errSecSuccess else { return [] }
        return (result as? [[String: Any]] ?? []).compactMap { $0[kSecAttrAccount as String] as? String }
    }

    private static func base(_ item: Item) -> [String: Any] {
        everything.merging([kSecAttrAccount as String: item.account]) { _, new in new }
    }

    private static var everything: [String: Any] {
        [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: service,
            kSecAttrSynchronizable as String: false,
        ]
    }
}

enum KeychainError: Error {
    case status(OSStatus)
}
