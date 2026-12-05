import Foundation
import Security

/// The API keys of the assistant, in the Mac's keychain: one per provider.
///
/// Never in the store, never in the settings file. Only Chjave reads them
/// back without asking: macOS ties the item to the app's signature.
enum Keychain {
    /// Where the keys are filed: "app.mindlet.chjave.assistant".
    private static var service: String {
        var service = "app.mindlet.chjave.assistant"
        #if DEBUG
            // Automated checks keep their keys apart from yours.
            if let suite = ProcessInfo.processInfo.environment["CHJAVE_DEFAULTS_SUITE"] {
                service += "." + suite
            }
        #endif
        return service
    }

    private static func query(_ account: String) -> [CFString: Any] {
        [kSecClass: kSecClassGenericPassword, kSecAttrService: service, kSecAttrAccount: account]
    }

    /// True if a key is saved for `account`. Reads no secret: macOS asks nothing.
    static func contains(_ account: String) -> Bool {
        var query = query(account)
        query[kSecReturnAttributes] = true
        return SecItemCopyMatching(query as CFDictionary, nil) == errSecSuccess
    }

    /// The key saved for `account`, if any.
    static func read(_ account: String) -> String? {
        var query = query(account)
        query[kSecReturnData] = true
        query[kSecMatchLimit] = kSecMatchLimitOne
        var result: CFTypeRef?
        guard SecItemCopyMatching(query as CFDictionary, &result) == errSecSuccess, let data = result as? Data else {
            return nil
        }
        return String(data: data, encoding: .utf8)
    }

    /// Saves `secret` for `account`, in place of the one there was.
    static func save(_ secret: String, for account: String) throws {
        let data = Data(secret.utf8)
        let update = SecItemUpdate(query(account) as CFDictionary, [kSecValueData: data] as CFDictionary)
        if update == errSecSuccess { return }
        guard update == errSecItemNotFound else { throw KeychainError(status: update) }
        var item = query(account)
        item[kSecValueData] = data
        item[kSecAttrLabel] = "Chjave – " + account
        let added = SecItemAdd(item as CFDictionary, nil)
        guard added == errSecSuccess else { throw KeychainError(status: added) }
    }

    /// Removes the key of `account`. Nothing to remove is not an error.
    static func delete(_ account: String) throws {
        let status = SecItemDelete(query(account) as CFDictionary)
        guard status == errSecSuccess || status == errSecItemNotFound else { throw KeychainError(status: status) }
    }
}

/// The keychain said no, with its own words.
struct KeychainError: LocalizedError {
    let status: OSStatus

    var errorDescription: String? {
        SecCopyErrorMessageString(status, nil) as String? ?? "OSStatus \(status)"
    }
}
