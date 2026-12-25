import ChjaveCore
import ChjaveKit
import CoreGraphics
import Foundation
import Observation

/// What the two forms share, a new entry and one being edited: the fields as
/// they are typed, the password with its generator, and the two-factor code
/// read from a picture.
@MainActor
@Observable
class EntryForm {
    /// Where the entry goes, folder included: "mindlet/notion".
    var path: String
    /// Every field but the password, which has its own model.
    var draft: SecretDraft {
        didSet {
            if draft.otp != oldValue.otp { qrProblem = nil }
        }
    }
    /// The password, typed or generated, and whether it is shown.
    let password: PasswordDraft
    /// Why the last QR code gave nothing.
    private(set) var qrProblem: LocalizedStringResource?
    let saving = Work()

    init(path: String, draft: SecretDraft = SecretDraft()) {
        self.path = path
        self.draft = draft
        password = PasswordDraft(text: draft.password)
    }

    var trimmedPath: String { path.trimmingCharacters(in: .whitespaces) }

    /// The address the codes come from: as pasted, or built from the secret
    /// alone, named after the entry.
    var otpAddress: String? { draft.otpAddress(for: trimmedPath) }

    var otpIsInvalid: Bool { draft.otpIsInvalid(for: trimmedPath) }

    /// What will be encrypted if the form is saved.
    var secret: SecretData { secret(of: draft) }

    final func secret(of draft: SecretDraft) -> SecretData {
        var draft = draft
        draft.password = password.text
        return draft.secret(for: trimmedPath)
    }

    /// Fills the code from a picture of its QR code. True when it held one.
    @discardableResult
    func readQr(_ image: CGImage?) async -> Bool {
        guard let image else {
            qrProblem = .otpQrNoImage
            return false
        }
        switch await TwoFactor.read(image) {
        case .address(let address):
            draft.otp = address
            return true
        case .problem(let problem):
            qrProblem = problem
            return false
        }
    }
}
