import ChjaveCore
import ChjaveKit
import CoreGraphics
import Foundation
import Observation

/// An entry being edited: a copy of its fields, changed freely until saved.
@MainActor
@Observable
final class EntryFormModel: EntryForm {
    let entry: Entry
    /// True when the form shows the variable and the expiry.
    let isDevSecret: Bool
    /// True while the address of the code is being typed or pasted, in
    /// place of the line that sums up the current setup.
    var isEditingOtp: Bool

    /// How many versions the entry has today.
    let versionCount: Int
    /// True when saving also sends the change to a remote.
    let isSent: Bool

    private let savedPassword: String

    init(entry: Entry, secret: SecretData, versionCount: Int, isSent: Bool) {
        self.entry = entry
        isDevSecret = secret.isDevSecret || entry.isDevSecret
        isEditingOtp = secret.otpUri?.nonBlank == nil
        savedPassword = secret.password
        self.versionCount = versionCount
        self.isSent = isSent
        super.init(path: entry.path, draft: SecretDraft(secret))
    }

    var passwordChanged: Bool { password.text != savedPassword }

    /// Changing the name moves the entry.
    var pathChanged: Bool { trimmedPath != entry.path }

    /// A name at the end, and no empty folder on the way: "perso/github".
    var pathIsValid: Bool {
        trimmedPath.split(separator: "/", omittingEmptySubsequences: false).allSatisfy { !$0.isEmpty }
    }

    var canSave: Bool {
        !password.text.isEmpty && !otpIsInvalid && pathIsValid && !draft.envIsInvalid && !draft.expiresIsInvalid
    }

    /// Reads a QR code, then sums it up on one line.
    override func readQr(_ image: CGImage?) async -> Bool {
        let isRead = await super.readQr(image)
        if isRead { isEditingOtp = false }
        return isRead
    }

    func removeOtp() {
        draft.otp = ""
        isEditingOtp = true
    }
}
