import ChjaveCore
import SwiftUI

/// The detail column while an entry is edited: the same fields, in the same
/// order, now open. The list beside it does not move.
struct EditView: View {
    let model: ManagerModel
    @Bindable var form: EntryFormModel
    @FocusState private var focus: Input?

    private enum Input: Hashable {
        case path, env, expires, username, url, password, otp, notes
    }

    var body: some View {
        VStack(spacing: 0) {
            DetailHead(kicker: Text(.editKicker), title: form.entry.path) {
                ActionButton(title: .editCancel, kind: .secondary, size: .small, key: "ESC") { model.cancelEdit() }
                ActionButton(title: .editSave, size: .small, key: "⌘↵") { model.save() }
                    .disabled(!form.canSave || form.isSaving)
            }
            ScrollView {
                VStack(alignment: .leading, spacing: 16) {
                    Field(
                        .newName, text: $form.path, mono: true, error: form.pathIsValid ? nil : .editPathInvalid,
                        help: form.pathIsValid ? .editPathHelp : nil, id: Input.path, focus: $focus)
                    if form.isDevSecret {
                        HStack(alignment: .top, spacing: 12) {
                            Field(
                                .newEnv, text: $form.env, prompt: variableFor(path: form.trimmedPath), mono: true,
                                error: form.envIsInvalid ? .newEnvInvalid : nil, id: Input.env, focus: $focus)
                            Field(
                                .newExpires, text: $form.expires, prompt: "2027-03-01", mono: true,
                                error: form.expiresIsInvalid ? .newExpiresInvalid : nil, id: Input.expires,
                                focus: $focus)
                        }
                    }
                    HStack(alignment: .top, spacing: 12) {
                        Field(.detailUsername, text: $form.username, id: Input.username, focus: $focus)
                        Field(.detailUrl, text: $form.url, prompt: "https://…", id: Input.url, focus: $focus)
                    }
                    password
                    otp
                    TextArea(label: .detailNotes, text: $form.notes, lines: 3, id: Input.notes, focus: $focus)
                    if let failure = form.failure { Banner(failure) }
                }
                .padding(.leading, 28)
                .padding(.trailing, 24)
                .padding(.vertical, 20)
            }
            .scrollIndicators(.never)
            .scrollBounceBehavior(.basedOnSize)
            if form.versionCount > 0 {
                // Said before saving, not after: what this will create.
                Banner(
                    form.isSent
                        ? .editNoteSent(next: form.versionCount + 1, current: form.versionCount)
                        : .editNoteLocal(next: form.versionCount + 1, current: form.versionCount)
                )
                .padding(.leading, 28)
                .padding(.trailing, 24)
                .padding(.bottom, 20)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        .onAppear { focus = .password }
        // Showing or masking swaps the field: put the keyboard back in it.
        // The new field only exists after this update: wait for it.
        .onChange(of: form.isRevealed) { Task { focus = .password } }
    }

    private var password: some View {
        VStack(alignment: .leading, spacing: 8) {
            Field(
                label: form.isDevSecret ? .detailValue : .detailPassword, text: $form.password, mono: form.isRevealed, isSecret: !form.isRevealed,
                error: form.password.isEmpty ? .editPasswordEmpty : nil, id: Input.password, focus: $focus
            ) {
                HStack(spacing: 16) {
                    RowAction(
                        label: form.isRevealed ? .detailHide : .detailReveal, key: "⌘R",
                        icon: form.isRevealed ? .Icons.eyeoff : .Icons.eye
                    ) { form.isRevealed.toggle() }
                    RowAction(label: .editGenerate, key: "⌘G", icon: .Icons.bolt) { form.generate() }
                }
            }
            HStack {
                StrengthMeter(strength: form.strength.strength, bits: form.strength.entropyBits)
                Spacer()
                if form.passwordChanged { SystemLabel(.editChanged, color: .ink) }
            }
        }
    }

    @ViewBuilder
    private var otp: some View {
        if let code = form.otp, !form.isEditingOtp {
            VStack(alignment: .leading, spacing: 6) {
                SystemLabel(.detailOtp)
                HStack(spacing: 10) {
                    Icon(.Icons.check).foregroundStyle(Color.ink)
                    Text(summary(code))
                        .font(Theme.sans(14))
                        .foregroundStyle(Color.ink)
                        .lineLimit(1)
                        .frame(maxWidth: .infinity, alignment: .leading)
                    // The code of now: what a site asks for to finish turning codes on.
                    if let address = form.otpAddress {
                        TimelineView(.periodic(from: .now, by: 1)) { timeline in
                            Text(verbatim: liveCode(address, at: timeline.date))
                                .font(Theme.mono(14, weight: .semibold))
                                .foregroundStyle(Color.ink)
                                .textSelection(.enabled)
                        }
                    }
                    ActionButton(title: .editOtpReplace, kind: .ghost, size: .small) {
                        form.isEditingOtp = true
                        focus = .otp
                    }
                    ActionButton(title: .editOtpRemove, kind: .danger, size: .small) {
                        form.removeOtp()
                        focus = .otp
                    }
                }
                .padding(.leading, 12)
                .padding(.trailing, 6)
                .padding(.vertical, 5)
                .background(Color.surface)
                .border(Color.hairline, width: 1)
            }
        } else {
            TwoFactorField(
                label: .detailOtp, text: $form.otpUri, address: form.otpAddress, problem: form.qrProblem,
                id: Input.otp, focus: $focus, paste: { model.pasteQr() },
                drop: { image in Task { await form.readQr(image) } })
        }
    }

    private func liveCode(_ address: String, at date: Date) -> String {
        (try? otpCode(uri: address, unixSeconds: UInt64(date.timeIntervalSince1970))).map { Formats.code($0.code) } ?? ""
    }

    private func summary(_ code: OtpCode) -> LocalizedStringResource {
        let digits = code.code.count
        let period = Int(code.period)
        guard let issuer = code.issuer?.nonBlank else { return .editOtpConfiguredNoIssuer(digits: digits, period: period) }
        return .editOtpConfigured(issuer: issuer, digits: digits, period: period)
    }
}

/// The strength of a password: four segments, a word, a count of bits.
struct StrengthMeter: View {
    let strength: Strength
    let bits: Double

    var body: some View {
        let bits = Int(bits.rounded())
        switch strength {
        case .weak: Meter(value: 1, label: .strengthWeak(bits: bits))
        case .fair: Meter(value: 2, label: .strengthFair(bits: bits))
        case .strong: Meter(value: 3, label: .strengthStrong(bits: bits))
        case .veryStrong: Meter(value: 4, label: .strengthVeryStrong(bits: bits))
        }
    }
}
