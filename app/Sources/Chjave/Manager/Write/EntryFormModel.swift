import ChjaveCore
import CoreGraphics
import Foundation
import Observation

/// An entry being edited: a copy of its fields, changed freely until saved.
@MainActor
@Observable
final class EntryFormModel {
    let entry: Entry
    /// Where the entry is, folder included. Changing it moves the entry.
    var path: String
    var username: String
    var url: String
    /// The password, typed or generated, and whether it is shown.
    let draft: PasswordDraft
    var password: String {
        get { draft.text }
        set { draft.text = newValue }
    }
    /// The `otpauth://` address the site gives, or the secret alone.
    /// Empty: no two-factor code.
    var otpUri: String {
        didSet { qrProblem = nil }
    }
    /// Why the last QR code gave nothing.
    var qrProblem: LocalizedStringResource?
    var notes: String
    /// The variable of a secret for developers. Empty: none.
    var env: String
    /// Its expiry, "2027-03-01". Empty: none.
    var expires: String
    /// True when the form shows the variable and the expiry.
    let isDevSecret: Bool

    var isRevealed: Bool {
        get { draft.isRevealed }
        set { draft.isRevealed = newValue }
    }
    /// True while the address of the code is being typed or pasted, in
    /// place of the line that sums up the current setup.
    var isEditingOtp: Bool
    var failure: Failure?
    var isSaving = false

    /// How many versions the entry has today.
    let versionCount: Int
    /// True when saving also sends the change to a remote.
    let isSent: Bool

    private let original: SecretData

    init(entry: Entry, secret: SecretData, versionCount: Int, isSent: Bool) {
        self.entry = entry
        path = entry.path
        original = secret
        username = secret.username ?? ""
        url = secret.url ?? ""
        draft = PasswordDraft(text: secret.password)
        otpUri = secret.otpUri ?? ""
        notes = secret.notes
        env = secret.env ?? ""
        expires = secret.expires ?? ""
        isDevSecret = secret.isDevSecret || entry.isDevSecret
        isEditingOtp = (secret.otpUri?.nonBlank) == nil
        self.versionCount = versionCount
        self.isSent = isSent
    }

    /// What will be written if the form is saved.
    var secret: SecretData {
        SecretData(
            password: password, username: username.nonBlank, url: url.nonBlank, otpUri: otpAddress,
            env: env.nonBlank, expires: expires.nonBlank, notes: notes)
    }

    var envIsInvalid: Bool { env.nonBlank.map { !isVariableName(name: $0) } ?? false }

    var expiresIsInvalid: Bool { expires.nonBlank.map { !isDay(text: $0) } ?? false }

    var passwordChanged: Bool { password != original.password }

    var trimmedPath: String { path.trimmingCharacters(in: .whitespaces) }

    var pathChanged: Bool { trimmedPath != entry.path }

    /// A name at the end, and no empty folder on the way: "perso/github".
    var pathIsValid: Bool {
        trimmedPath.split(separator: "/", omittingEmptySubsequences: false).allSatisfy { !$0.isEmpty }
    }

    /// The two-factor setup, read from the address. Nil while it is empty
    /// or not valid.
    var otp: OtpCode? {
        guard let otpAddress else { return nil }
        return try? otpCode(uri: otpAddress, unixSeconds: UInt64(Date.now.timeIntervalSince1970))
    }

    /// The address the codes come from: as pasted, or built from the
    /// secret alone, named after the entry.
    var otpAddress: String? { TwoFactor.address(otpUri, entryPath: trimmedPath) }

    var otpIsInvalid: Bool { otpUri.nonBlank != nil && otpAddress == nil }

    /// Fills the code from a picture of its QR code, then sums it up.
    func readQr(_ image: CGImage?) async {
        guard let image else { return qrProblem = .otpQrNoImage }
        switch await TwoFactor.read(image) {
        case .address(let address):
            otpUri = address
            isEditingOtp = false
        case .problem(let problem): qrProblem = problem
        }
    }

    var canSave: Bool { !password.isEmpty && !otpIsInvalid && pathIsValid && !envIsInvalid && !expiresIsInvalid }

    /// Replaces the password with a fresh one, shown so it can be checked.
    func generate(with settings: GeneratorSettings) {
        draft.generate(with: settings)
    }

    func removeOtp() {
        otpUri = ""
        isEditingOtp = true
    }
}
