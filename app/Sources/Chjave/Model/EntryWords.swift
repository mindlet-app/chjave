import ChjaveCore
import ChjaveKit
import Foundation

/// The words of the Mac for what ChjaveKit only names: a field, an expiry.

extension EntryField {
    /// Above its value. The first field of a secret for developers is its
    /// value, not a password.
    func label(isDev: Bool) -> LocalizedStringResource {
        switch self {
        case .password: isDev ? .detailValue : .detailPassword
        case .username: .detailUsername
        case .url: .detailUrl
        case .otp: .detailOtp
        case .env: .historyFieldEnv
        case .expires: .historyFieldExpires
        case .notes: .detailNotes
        }
    }

    /// On its own, in a list of what changed: "password, notes".
    var name: LocalizedStringResource {
        switch self {
        case .password: .historyFieldPassword
        case .username: .historyFieldUsername
        case .url: .historyFieldUrl
        case .otp: .historyFieldOtp
        case .env: .historyFieldEnv
        case .expires: .historyFieldExpires
        case .notes: .historyFieldNotes
        }
    }

    /// On its own line, beside a box to tick.
    var title: LocalizedStringResource {
        switch self {
        case .password: .historyFieldPasswordTitle
        case .username: .historyFieldUsernameTitle
        case .url: .historyFieldUrlTitle
        case .otp: .historyFieldOtpTitle
        case .env: .historyFieldEnvTitle
        case .expires: .historyFieldExpiresTitle
        case .notes: .historyFieldNotesTitle
        }
    }

    /// In a sentence: "You changed the password of vela/ovh".
    var nameInSentence: LocalizedStringResource {
        switch self {
        case .password: .journalFieldPassword
        case .username: .journalFieldUsername
        case .url: .journalFieldUrl
        case .otp: .journalFieldOtp
        case .env: .journalFieldEnv
        case .expires: .journalFieldExpires
        case .notes: .journalFieldNotes
        }
    }

    /// "a, b and c", from the names a change gives. One it does not know is
    /// left out.
    static func list(_ names: [String], _ words: (EntryField) -> LocalizedStringResource) -> String {
        ListFormatter.localizedString(
            byJoining: names.compactMap(EntryField.init).map { String(localized: words($0)) })
    }
}

extension Expiry {
    /// "in 86 days", "expired 4 days ago".
    var words: LocalizedStringResource {
        switch self {
        case .expired(0): .expiryToday
        case .expired(let days): .expiryAgo(days: days)
        case .soon(1): .expiryTomorrow
        case .soon(let days), .later(let days): .expiryIn(days: days)
        }
    }

    /// The short word of a line in the list. Nil when nothing is due.
    var tag: LocalizedStringResource? {
        switch self {
        case .expired: .tagExpired
        case .soon(let days): .tagDaysLeft(days: days)
        case .later: nil
        }
    }
}

extension GeneratorSettings {
    /// The recipe in a few words, on the closed line: "20 characters,
    /// digits, symbols", "a 6-digit code".
    var summary: String {
        guard kind == .random else { return String(localized: .generatorSummaryPin(length: length)) }
        var parts = [String(localized: .generatorSummaryLength(length: length))]
        if digits { parts.append(String(localized: .generatorSummaryDigits)) }
        if symbols { parts.append(String(localized: .generatorSummarySymbols)) }
        if avoidLookalikes { parts.append(String(localized: .generatorSummaryLookalikes)) }
        return parts.joined(separator: ", ")
    }
}

extension Work {
    /// Why it failed, in words.
    var failure: Failure? { error.map { Failure($0) } }
}
