import ChjaveAssistant
import ChjaveCore
import Foundation

/// An error, said the way the interface says things: what happened, then
/// what to do. The core names the error; this file gives it words, in the
/// languages of the String Catalog.
struct Failure: Equatable {
    /// The small label above: "decryption impossible".
    let label: LocalizedStringResource
    /// One sentence: what happened.
    let title: LocalizedStringResource
    /// What to do about it.
    let detail: LocalizedStringResource
    /// The original message of GnuPG or Git, for who wants to search for it.
    var technical: String?

    init(_ error: any Error) {
        guard let error = error as? VaultError else {
            self.init(label: .errorLabelGeneric, title: .errorUnknownTitle, detail: .errorUnknownDetail)
            technical = error.localizedDescription
            return
        }
        switch error {
        case .StoreMissing(let path):
            self.init(label: .errorLabelStore, title: .errorStoreMissingTitle, detail: .errorStoreMissingDetail(path: path))
        case .StoreUnreadable(let path, let reason):
            self.init(label: .errorLabelStore, title: .errorStoreUnreadableTitle, detail: .errorStoreUnreadableDetail(path: path))
            technical = reason
        case .EntryNotFound(let path):
            self.init(label: .errorLabelEntry, title: .errorEntryNotFoundTitle(path: path), detail: .errorEntryNotFoundDetail)
        case .EntryExists(let path):
            self.init(label: .errorLabelEntry, title: .errorEntryExistsTitle(path: path), detail: .errorEntryExistsDetail)
        case .InvalidName:
            self.init(label: .errorLabelEntry, title: .errorInvalidNameTitle, detail: .errorInvalidNameDetail)
        case .GpgMissing:
            self.init(label: .errorLabelDecryption, title: .errorGpgMissingTitle, detail: .errorGpgMissingDetail)
        case .KeyMissing(let key):
            self.init(label: .errorLabelDecryption, title: .errorKeyMissingTitle, detail: .errorKeyMissingDetail(key: key))
        case .KeyLocked:
            self.init(label: .errorLabelDecryption, title: .errorKeyLockedTitle, detail: .errorKeyLockedDetail)
        case .NoRecipients:
            self.init(label: .errorLabelEncryption, title: .errorNoRecipientsTitle, detail: .errorNoRecipientsDetail)
        case .RecipientUnusable(let key):
            self.init(label: .errorLabelEncryption, title: .errorRecipientUnusableTitle, detail: .errorRecipientUnusableDetail(key: key))
        case .NoKeyFound:
            self.init(label: .errorLabelSharing, title: .errorNoKeyFoundTitle, detail: .errorNoKeyFoundDetail)
        case .LastOwnKey:
            self.init(label: .errorLabelSharing, title: .errorLastOwnKeyTitle, detail: .errorLastOwnKeyDetail)
        case .Gpg(let message):
            self.init(label: .errorLabelDecryption, title: .errorGpgTitle, detail: .errorGpgDetail)
            technical = message
        case .NoOtp:
            self.init(label: .errorLabelOtp, title: .errorNoOtpTitle, detail: .errorNoOtpDetail)
        case .InvalidOtp:
            self.init(label: .errorLabelOtp, title: .errorInvalidOtpTitle, detail: .errorInvalidOtpDetail)
        case .GitMissing:
            self.init(label: .errorLabelSync, title: .errorGitMissingTitle, detail: .errorGitMissingDetail)
        case .NotARepository, .NoRemote:
            self.init(label: .errorLabelSync, title: .errorNoRemoteTitle, detail: .errorNoRemoteDetail)
        case .Offline:
            self.init(label: .errorLabelSync, title: .errorOfflineTitle, detail: .errorOfflineDetail)
        case .Conflict:
            self.init(label: .errorLabelSync, title: .errorConflictTitle, detail: .errorConflictDetail)
        case .Git(let message):
            self.init(label: .errorLabelSync, title: .errorGitTitle, detail: .errorGitDetail)
            technical = message
        case .SpaceOverlap(let path):
            self.init(label: .errorLabelSpace, title: .errorSpaceOverlapTitle(path: path), detail: .errorSpaceOverlapDetail)
        case .NotAStore:
            self.init(label: .errorLabelSpace, title: .errorNotAStoreTitle, detail: .errorNotAStoreDetail)
        case .RemoteNotEmpty:
            self.init(label: .errorLabelSpace, title: .errorRemoteNotEmptyTitle, detail: .errorRemoteNotEmptyDetail)
        case .Unsent:
            self.init(label: .errorLabelSpace, title: .errorUnsentTitle, detail: .errorUnsentDetail)
        case .GitHub(let message):
            self.init(label: .errorLabelSpace, title: .errorGithubTitle, detail: .errorGithubDetail)
            technical = message
        case .FileNotFound(let name):
            self.init(label: .errorLabelFile, title: .errorFileNotFoundTitle(name: name), detail: .errorFileNotFoundDetail)
        case .FileExists(let name):
            self.init(label: .errorLabelFile, title: .errorFileExistsTitle(name: name), detail: .errorFileExistsDetail)
        case .InvalidFileName:
            self.init(label: .errorLabelFile, title: .errorFileNameTitle, detail: .filesNameInvalid)
        case .FileTooBig(let size):
            self.init(
                label: .errorLabelFile, title: .errorFileTooBigTitle(size: Formats.size(size)), detail: .errorFileTooBigDetail)
        case .Io(let message):
            self.init(label: .errorLabelGeneric, title: .errorUnknownTitle, detail: .errorUnknownDetail)
            technical = message
        // The engines of the iPhone only: the Mac uses the gpg and git programs.
        case .PublicKeyMissing(let key):
            self.init(label: .errorLabelEncryption, title: .errorRecipientUnusableTitle, detail: .errorRecipientUnusableDetail(key: key))
        case .OpenPgp(let message):
            self.init(label: .errorLabelDecryption, title: .errorGpgTitle, detail: .errorGpgDetail)
            technical = message
        case .AccessDenied(let message):
            self.init(label: .errorLabelSync, title: .errorAccessTitle, detail: .errorAccessDetail)
            technical = message
        case .HostKeyChanged(let message):
            self.init(label: .errorLabelSync, title: .errorGitTitle, detail: .errorGitDetail)
            technical = message
        }
    }

    /// Why the assistant gave no answer. `provider` is its name: "Anthropic".
    init(assistant error: any Error, provider: String) {
        guard let error = error as? AssistantError else {
            self.init(error)
            return
        }
        let label = LocalizedStringResource.errorLabelAssistant
        switch error {
        case .noKey:
            self.init(label: label, title: .assistantErrorNoKeyTitle, detail: .assistantErrorNoKeyDetail)
        case .keyRejected:
            self.init(
                label: label, title: .assistantErrorKeyRejectedTitle(provider: provider),
                detail: .assistantErrorKeyRejectedDetail)
        case .noCredit:
            self.init(
                label: label, title: .assistantErrorNoCreditTitle, detail: .assistantErrorNoCreditDetail(provider: provider))
        case .busy:
            self.init(label: label, title: .assistantErrorBusyTitle, detail: .assistantErrorLaterDetail)
        case .unavailable:
            self.init(
                label: label, title: .assistantErrorUnavailableTitle(provider: provider), detail: .assistantErrorLaterDetail)
        case .offline:
            self.init(label: label, title: .errorOfflineTitle, detail: .assistantErrorOfflineDetail)
        case .refused:
            self.init(label: label, title: .assistantErrorRefusedTitle, detail: .assistantErrorRefusedDetail)
        case .unreadable(let reason):
            self.init(label: label, title: .assistantErrorUnreadableTitle, detail: .assistantErrorUnreadableDetail)
            technical = reason
        case .rejected(let status, let message):
            self.init(label: label, title: .assistantErrorUnreadableTitle, detail: .assistantErrorUnreadableDetail)
            technical = "HTTP \(status) " + message
        }
    }

    init(label: LocalizedStringResource, title: LocalizedStringResource, detail: LocalizedStringResource) {
        self.label = label
        self.title = title
        self.detail = detail
    }
}
