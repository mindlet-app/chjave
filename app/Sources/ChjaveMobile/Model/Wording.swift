import ChjaveCore
import ChjaveKit
import Foundation
import LocalAuthentication

/// An error, in one or two sentences for people: what happened, then what
/// to do. The core names the error; this gives it words.
func describe(_ error: any Error) -> String {
    switch error {
    case let error as VaultError: describe(error)
    case let error as LAError where error.code == .userCancel || error.code == .appCancel || error.code == .systemCancel:
        String(localized: "Face ID was cancelled.")
    case let error as LAError where error.code == .biometryNotEnrolled || error.code == .biometryNotAvailable:
        String(localized: "Face ID is not set up on this iPhone. Use the passphrase.")
    case let error as LAError where error.code == .biometryLockout:
        String(localized: "Face ID is locked after too many tries. Use the passphrase.")
    case is LAError:
        String(localized: "Face ID did not recognise you.")
    case UnlockError.noSavedPassphrase:
        String(localized: "Face ID changed on this iPhone: enter the passphrase once to turn it on again.")
    case NothingToCopy.username:
        String(localized: "This entry has no username.")
    case NothingToCopy.field:
        String(localized: "There is nothing to copy here.")
    case is KeychainError:
        String(localized: "The keychain of this iPhone refused to keep the secret.")
    default:
        error.localizedDescription
    }
}

extension String {
    /// A repository that is not here yet, and does not answer.
    static var unreachable: String {
        String(localized: "The repository does not answer. Check its address and your network.")
    }
}

/// The entry has nothing under the name asked for.
enum NothingToCopy: Error {
    case username, field
}

extension Work {
    /// Why it failed, in the words of the iPhone.
    var failure: String? { error.map(describe) }
}

extension SyncActivity {
    /// Why the last sync did not end well. Nil when it did.
    var failure: String? {
        switch self {
        case .idle, .syncing: nil
        case .offline: describe(VaultError.Offline)
        case .conflict: describe(VaultError.Conflict)
        case .failed(let error): describe(error)
        }
    }
}

private func describe(_ error: VaultError) -> String {
    switch error {
    case .StoreMissing, .StoreUnreadable, .NotARepository:
        String(localized: "The store on this iPhone cannot be read. Fetch it again from Settings.")
    case .EntryNotFound(let path):
        String(localized: "No entry is named \(path).")
    case .EntryExists(let path):
        String(localized: "An entry named \(path) already exists.")
    case .InvalidName:
        String(localized: "This name cannot be used for an entry.")
    case .GpgMissing, .Gpg, .OpenPgp:
        String(localized: "This file cannot be decrypted. It may be damaged, or written in a way Chjave does not read yet.")
    case .KeyMissing:
        String(localized: "This entry is not encrypted for your key. Ask whoever shares the folder to add you.")
    case .KeyLocked(let detail) where detail.contains("passphrase"):
        String(localized: "This passphrase does not open the key.")
    case .KeyLocked:
        String(localized: "The key is locked.")
    case .NoRecipients:
        String(localized: "The store does not say who to encrypt for: its .gpg-id file is missing.")
    case .RecipientUnusable(let key):
        String(localized: "The key \(key) cannot encrypt: it expired or was revoked.")
    case .PublicKeyMissing(let key):
        String(localized: "This folder is shared with \(key), whose public key is not on this iPhone yet.")
    case .NoKeyFound:
        String(localized: "This file holds no private key. On the Mac, export it with gpg --armor --export-secret-keys.")
    case .LastOwnKey:
        String(localized: "No key of yours would be left to open this folder.")
    case .NoOtp:
        String(localized: "This entry has no two-factor code.")
    case .InvalidOtp:
        String(localized: "The two-factor setup of this entry is not valid.")
    case .GitMissing, .NoRemote:
        String(localized: "This store has no remote to sync with.")
    case .Offline:
        String(localized: "The remote cannot be reached. Changes wait here until the network comes back.")
    case .Conflict:
        String(localized: "The same entry changed here and elsewhere. Choose what stays from the list of entries.")
    case .AccessDenied:
        String(localized: "The remote refused this iPhone. Add its SSH key to the repository as a deploy key, with write access.")
    case .HostKeyChanged(let host):
        String(localized: "\(host) answered with another identity than the one known. Someone may be in between: nothing was sent.")
    case .SpaceOverlap(let path):
        String(localized: "\(path) already touches a shared space. One cannot hold another.")
    case .NotAStore:
        String(localized: "This repository holds no passwords.")
    case .RemoteNotEmpty:
        String(localized: "This repository is not empty.")
    case .Unsent:
        String(localized: "Some changes were not sent yet. Sync first.")
    case .GitHub(let message):
        String(localized: "GitHub refused: \(message)")
    case .Git(let message):
        String(localized: "Git failed: \(message)")
    case .FileNotFound(let name):
        String(localized: "No file is named \(name).")
    case .FileExists(let name):
        String(localized: "A file named \(name) is already there.")
    case .InvalidFileName:
        String(localized: "This name cannot be used for a file.")
    case .FileTooBig:
        String(localized: "This file is too big: the store keeps every file for ever.")
    case .Io(let message):
        message
    }
}
