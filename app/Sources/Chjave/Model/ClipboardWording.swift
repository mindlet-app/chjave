import Foundation

/// The words for what is in the clipboard. The island and the footer of the
/// main window say the same thing: they read it here.
extension ClipboardModel.Banner {
    var copy: ClipboardModel.Copy? {
        if case .copied(let copy) = self { copy } else { nil }
    }

    /// "PASSWORD COPIED", "CLIPBOARD CLEARED"…
    var title: LocalizedStringResource {
        switch copy?.kind {
        case .password: .noticePasswordTitle
        case .otp: .noticeOtpTitle
        case .username: .noticeUsernameTitle
        case .export: .noticeExportTitle
        case .reference: .noticeReferenceTitle
        case .commit: .noticeCommitTitle
        case nil: .noticeClearedTitle
        }
    }

    /// Where it comes from, and the value itself when it is not a secret.
    var origin: String {
        guard let copy else { return String(localized: .noticeClearedDetail) }
        return switch copy.kind {
        case .password, .otp, .export: copy.entryPath
        case .username, .reference, .commit: String(localized: .noticePlainDetail(path: copy.entryPath, value: copy.visibleValue ?? ""))
        }
    }

    /// The same with the time left, as a sentence: for the footer, which has
    /// room for it, and for VoiceOver, which cannot see a countdown.
    func detail(at now: Date) -> LocalizedStringResource {
        guard let copy else { return .noticeClearedDetail }
        let seconds = max(Int((copy.expiresAt?.timeIntervalSince(now) ?? 0).rounded(.up)), 0)
        return switch copy.kind {
        case .password: .noticePasswordDetail(path: copy.entryPath, seconds: seconds)
        case .otp: .noticeOtpDetail(path: copy.entryPath, seconds: seconds)
        case .export: .noticeExportDetail(path: copy.entryPath, seconds: seconds)
        case .username, .reference, .commit: .noticePlainDetail(path: copy.entryPath, value: copy.visibleValue ?? "")
        }
    }

    /// How much of its time a secret has left, from 1 down to 0. What does
    /// not expire stays at 1.
    func remaining(at now: Date) -> Double {
        guard let copy else { return 0 }
        guard let expiresAt = copy.expiresAt else { return 1 }
        let lifetime = expiresAt.timeIntervalSince(copy.copiedAt)
        guard lifetime > 0 else { return 0 }
        return min(max(expiresAt.timeIntervalSince(now) / lifetime, 0), 1)
    }
}
