import ChjaveCore
import Foundation
import Observation

/// The first launch, in four steps: the store, the key, Face ID, ready.
@MainActor
@Observable
final class SetupModel {
    enum Step: Int, CaseIterable {
        case remote = 1, key, unlock, ready
    }

    var step: Step = .remote
    var isWorking = false
    var failure: String?

    // Step 1: the store.
    var remoteURL = Preferences.remote
    var httpsUser = Preferences.httpsUser
    var httpsToken = ""
    /// The SSH key this iPhone made for itself: its public half, to add to
    /// the remote.
    private(set) var sshKey: SshKeyPair?
    private(set) var entryCount = 0
    private(set) var folderCount = 0

    // Step 2: the key.
    private(set) var key: KeyInfo?

    // Step 3: Face ID.
    var passphrase = ""
    var useFaceID = true
    private(set) var faceIDSaved = false

    private let vault: VaultModel

    init(vault: VaultModel) {
        self.vault = vault
    }

    var isHTTPS: Bool {
        remoteURL.lowercased().hasPrefix("https://")
    }

    // MARK: Step 1

    /// Makes the iPhone's SSH key the first time, or reads the one it has.
    func prepareSSHKey() {
        guard sshKey == nil else { return }
        do {
            if let existing = try Keychain.text(.sshKey) {
                sshKey = try sshPublicKey(privateKey: existing)
            } else {
                // The comment ends the public line: on GitHub it tells this
                // key from the Mac's.
                let pair = try generateSshKey(comment: "chjave-iphone")
                try Keychain.save(pair.privateKey, as: .sshKey)
                sshKey = pair
            }
        } catch {
            failure = describe(error)
        }
    }

    /// Clones the store into the app.
    func clone() async {
        let url = remoteURL.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !url.isEmpty else { return }
        failure = nil
        isWorking = true
        defer { isWorking = false }
        do {
            Preferences.remote = url
            if isHTTPS {
                Preferences.httpsUser = httpsUser
                if httpsToken.isEmpty { Keychain.delete(.httpsToken) } else { try Keychain.save(httpsToken, as: .httpsToken) }
            }
            try? FileManager.default.removeItem(at: Places.store)
            try Places.prepare()
            let access = vault.access()
            let store = Places.path(Places.store)
            entryCount = Int(try await VaultModel.background {
                try cloneStoreNative(url: url, storePath: store, access: access)
            })
            folderCount = Set(Self.topFolders(in: Places.store)).count
            step = .key
        } catch {
            try? FileManager.default.removeItem(at: Places.store)
            failure = describe(error)
        }
    }

    // MARK: Step 2

    /// Reads an exported private key and keeps it in the keychain.
    func importKey(_ data: Data) {
        failure = nil
        do {
            let keys = try vault.keyring.importSecretKeys(data: data)
            guard let first = keys.first else { throw VaultError.NoKeyFound }
            try Keychain.save(data, as: .secretKey)
            key = first
            step = .unlock
        } catch {
            failure = describe(error)
        }
    }

    func importKey(text: String) {
        importKey(Data(text.utf8))
    }

    // MARK: Step 3

    /// Checks the passphrase on the key, and keeps it behind Face ID.
    func unlock() async {
        failure = nil
        isWorking = true
        defer { isWorking = false }
        let keyring = vault.keyring
        let passphrase = passphrase
        do {
            try await VaultModel.background { try keyring.unlock(passphrase: passphrase) }
        } catch {
            failure = describe(error)
            return
        }
        if useFaceID {
            do {
                try Keychain.save(passphrase, as: .passphrase)
                Preferences.faceID = true
                faceIDSaved = true
            } catch {
                Preferences.faceID = false
            }
        } else {
            Keychain.delete(.passphrase)
            Preferences.faceID = false
        }
        self.passphrase = ""
        step = .ready
    }

    // MARK: Step 4

    func finish() {
        do {
            try vault.finishSetup()
        } catch {
            failure = describe(error)
        }
    }

    // MARK: Private

    private static func topFolders(in store: URL) -> [String] {
        let items = (try? FileManager.default.contentsOfDirectory(
            at: store, includingPropertiesForKeys: [.isDirectoryKey], options: .skipsHiddenFiles
        )) ?? []
        return items.filter { (try? $0.resourceValues(forKeys: [.isDirectoryKey]).isDirectory) == true }
            .map(\.lastPathComponent)
    }
}
