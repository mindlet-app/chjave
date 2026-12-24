import Foundation
import LocalAuthentication
import Security

/// The secrets of this iPhone, in its keychain.
///
/// Every item is "this device only": never synced to iCloud, never restored
/// on another phone from a backup. The passphrase of the key is behind Face
/// ID as well: the keychain itself refuses it without a face, and forgets it
/// when the enrolled faces change.
enum Keychain {
    enum Item: String, CaseIterable {
        /// The private OpenPGP key, as GnuPG exports it: still protected by
        /// its passphrase.
        case secretKey = "openpgp.secret-key"
        /// The passphrase of that key, released by Face ID only.
        case passphrase = "openpgp.passphrase"
        /// The SSH key this iPhone made for itself, to reach the remote.
        case sshKey = "ssh.private-key"
        /// A token, for a remote reached over HTTPS.
        case httpsToken = "git.https-token"
    }

    private static let service = "app.mindlet.chjave"

    /// Stores `data` as `item`, replacing what was there.
    static func save(_ data: Data, as item: Item) throws(KeychainError) {
        delete(item)
        var query = base(item)
        query[kSecValueData as String] = data
        switch item {
        case .passphrase:
            var error: Unmanaged<CFError>?
            guard let access = SecAccessControlCreateWithFlags(
                nil, kSecAttrAccessibleWhenPasscodeSetThisDeviceOnly, .biometryCurrentSet, &error
            ) else {
                throw .status(errSecParam)
            }
            query[kSecAttrAccessControl as String] = access
        case .sshKey, .httpsToken:
            // A sync may run while the iPhone is locked, after the first unlock.
            query[kSecAttrAccessible as String] = kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
        case .secretKey:
            query[kSecAttrAccessible as String] = kSecAttrAccessibleWhenUnlockedThisDeviceOnly
        }
        let status = SecItemAdd(query as CFDictionary, nil)
        guard status == errSecSuccess else { throw .status(status) }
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

    private static func base(_ item: Item) -> [String: Any] {
        [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: service,
            kSecAttrAccount as String: item.rawValue,
            kSecAttrSynchronizable as String: false,
        ]
    }
}

enum KeychainError: Error {
    case status(OSStatus)
}
