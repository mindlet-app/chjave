import ChjaveCore
import ChjaveKit
import Foundation
import Observation

/// The first launch, in four steps: the store, the key, Face ID, ready.
@MainActor
@Observable
final class SetupModel {
    enum Step: Int, CaseIterable {
        case remote = 1, key, unlock, ready
    }

    private(set) var step: Step = .remote

    // Step 1: the store.
    private(set) var host: GitHost
    /// The owner and the repository on a known host, the full address on
    /// another one.
    var typedAddress: String
    var httpsUser = Preferences.httpsUser
    var httpsToken = (try? Keychain.text(.httpsToken)) ?? ""
    /// The SSH key this iPhone made for itself: its public half, to add to
    /// the remote.
    private(set) var sshKey: SshKeyPair?
    /// The key was already there: the repository may know it.
    private(set) var hadSSHKey = false
    private(set) var entryCount = 0
    private(set) var folderCount = 0

    // Step 2: the key.
    private(set) var key: KeyInfo?

    // Step 3: Face ID.
    var passphrase = ""
    var useFaceID = true
    private(set) var faceIDSaved = false

    private let work = Work()
    private let vault: PhoneVault

    init(vault: PhoneVault) {
        self.vault = vault
        (host, typedAddress) = GitHost.split(Preferences.remote)
    }

    var isWorking: Bool { work.isRunning }

    var failure: String? {
        // Nothing waits here yet: the usual sentence says it does.
        if case VaultError.Offline? = work.error { return .unreachable }
        return work.failure
    }

    /// The Git address of the store, as Git takes it.
    var remoteURL: String { host.address(of: typedAddress) }

    var isHTTPS: Bool {
        remoteURL.lowercased().hasPrefix("https://")
    }

    // MARK: Step 1

    /// Changes the host, and keeps the repository already typed.
    func choose(_ newHost: GitHost) {
        guard newHost != host else { return }
        typedAddress = newHost == .other ? remoteURL : GitHost.path(of: remoteURL)
        host = newHost
    }

    /// A full address typed or pasted after the name of a host: it says
    /// itself where it goes.
    func recognizeAddress() {
        guard host != .other, typedAddress.contains("@") || typedAddress.contains("://") else { return }
        (host, typedAddress) = GitHost.split(typedAddress)
    }

    /// Makes the iPhone's SSH key the first time, or reads the one it has.
    func prepareSSHKey() {
        guard sshKey == nil else { return }
        hadSSHKey = Keychain.contains(.sshKey)
        do {
            sshKey = try Keychain.sshKey(.sshKey, comment: "chjave-iphone")
        } catch {
            work.fail(error)
        }
    }

    /// Clones the store into the app.
    func clone() async {
        let url = remoteURL
        guard !url.isEmpty else { return }
        let count = await work.run {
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
                return Int(try await offMain { try cloneStoreNative(url: url, storePath: store, access: access) })
            } catch {
                try? FileManager.default.removeItem(at: Places.store)
                throw error
            }
        }
        guard let count else { return }
        entryCount = count
        folderCount = Self.topFolders(in: Places.store).count
        step = .key
    }

    // MARK: Step 2

    /// Reads an exported private key and keeps it in the keychain.
    func importKey(_ data: Data) {
        work.forgetError()
        do {
            let keys = try vault.keyring.importSecretKeys(data: data)
            guard let first = keys.first else { throw VaultError.NoKeyFound }
            try Keychain.save(data, as: .secretKey)
            key = first
            step = .unlock
        } catch {
            work.fail(error)
        }
    }

    func importKey(text: String) {
        importKey(Data(text.utf8))
    }

    // MARK: Step 3

    /// Checks the passphrase on the key, and keeps it behind Face ID.
    func unlock() async {
        let keyring = vault.keyring
        let passphrase = passphrase
        guard await work.completes({ try await offMain { try keyring.unlock(passphrase: passphrase) } }) else { return }
        faceIDSaved = useFaceID && (try? Keychain.save(passphrase, as: .passphrase)) != nil
        if !useFaceID { Keychain.delete(.passphrase) }
        Preferences.faceID = faceIDSaved
        self.passphrase = ""
        step = .ready
    }

    // MARK: Step 4

    func finish() {
        do {
            try vault.finishSetup()
        } catch {
            work.fail(error)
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
