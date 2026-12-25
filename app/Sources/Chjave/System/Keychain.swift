import Foundation
import Security

/// The API keys of the assistant, in the Mac's keychain: one per provider.
///
/// Never in the store, never in the settings file. Only Chjave reads them
/// back without asking: macOS ties the item to the app's signature.
enum Keychain {
    /// Where the keys are filed: "app.chjave.assistant".
    private static var service: String { service(of: "app.chjave") }
    private static var formerService: String { service(of: FormerIdentity.id) }

    private static func service(of app: String) -> String {
        var service = app + ".assistant"
        #if DEBUG
            // Automated checks keep their keys apart from yours.
            if let suite = ProcessInfo.processInfo.environment["CHJAVE_DEFAULTS_SUITE"] {
                service += "." + suite
            }
        #endif
        return service
    }

    private static func query(_ account: String, in service: String = service) -> [CFString: Any] {
        [kSecClass: kSecClassGenericPassword, kSecAttrService: service, kSecAttrAccount: account]
    }

    /// True if a key is saved for `account`. Reads no secret: macOS asks nothing.
    static func contains(_ account: String) -> Bool {
        [service, formerService].contains { service in
            var query = query(account, in: service)
            query[kSecReturnAttributes] = true
            return SecItemCopyMatching(query as CFDictionary, nil) == errSecSuccess
        }
    }

    /// The key saved for `account`, if any. One saved under the former name of
    /// the app moves here the first time: macOS asks the person once, since
    /// that item was tied to another app.
    static func read(_ account: String) -> String? {
        if let key = read(account, in: service) { return key }
        guard let key = read(account, in: formerService) else { return nil }
        // Saving takes the former one away. Refused, it stays, and still serves.
        try? save(key, for: account)
        return key
    }

    private static func read(_ account: String, in service: String) -> String? {
        var query = query(account, in: service)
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
        try write(secret, for: account)
        // The new one is read first: a former one that stays does no harm.
        try? delete(account, in: formerService)
    }

    private static func write(_ secret: String, for account: String) throws {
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
        try delete(account, in: service)
        try delete(account, in: formerService)
    }

    private static func delete(_ account: String, in service: String) throws {
        let status = SecItemDelete(query(account, in: service) as CFDictionary)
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
