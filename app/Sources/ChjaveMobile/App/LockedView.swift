import ChjaveKit
import LocalAuthentication
import SwiftUI

/// The vault, closed. Face ID starts on its own; the passphrase is the way
/// back when it fails. Nothing of the store shows before.
struct LockedView: View {
    @Environment(PhoneVault.self) private var vault
    @State private var isAskingPassphrase = false
    @State private var passphrase = ""
    @State private var work = Work()
    /// Read once: it asks the keychain.
    @State private var canUseFaceID = false
    @FocusState private var isFocused: Bool

    var body: some View {
        VStack(spacing: 0) {
            Spacer()
            Mark(size: 64)
                .padding(.bottom, 28)
            Text(verbatim: "Chjave")
                .font(.inter(30, relativeTo: .largeTitle))
                .foregroundStyle(.ink)
            SystemLabel("Locked")
                .padding(.top, 6)
            if let key = vault.key {
                SystemLabel(verbatim: Fingerprint.short(key.fingerprint), color: .tertiaryInk)
                    .padding(.top, 2)
            }
            Spacer()
            if isAskingPassphrase {
                passphraseField
            } else if let failure = work.failure {
                Text(failure)
                    .font(.inter(15))
                    .foregroundStyle(.danger)
                    .multilineTextAlignment(.center)
                    .padding(.horizontal, 24)
            }
            Spacer()
            actions
        }
        .padding(.horizontal, 20)
        .padding(.bottom, 12)
        .frame(maxWidth: .infinity)
        .background(Color.paper)
        .task {
            canUseFaceID = FaceID.isOn
            if canUseFaceID { await faceID() } else { isAskingPassphrase = true }
        }
    }

    private var passphraseField: some View {
        VStack(alignment: .leading, spacing: 8) {
            SystemLabel("Passphrase of the key")
            SecureField("Passphrase", text: $passphrase)
                .font(.mono(16, weight: .regular, relativeTo: .body))
                .textContentType(.password)
                .focused($isFocused)
                .submitLabel(.go)
                .onSubmit { Task { await enter() } }
                .padding(.horizontal, 12)
                .frame(minHeight: 48)
                .border(Color.ink, width: 1)
            if let failure = work.failure {
                Text(failure)
                    .font(.inter(14))
                    .foregroundStyle(.danger)
            }
        }
        .onAppear { isFocused = true }
    }

    @ViewBuilder
    private var actions: some View {
        if isAskingPassphrase {
            Button {
                Task { await enter() }
            } label: {
                if work.isRunning { ProgressView() } else { Text("Unlock") }
            }
            .buttonStyle(.chjave)
            .disabled(passphrase.isEmpty || work.isRunning)
            if canUseFaceID {
                Button("Use Face ID") {
                    isAskingPassphrase = false
                    Task { await faceID() }
                }
                .buttonStyle(.textLink)
            }
        } else {
            Button {
                Task { await faceID() }
            } label: {
                Label {
                    Text("Unlock with Face ID")
                } icon: {
                    Icon(.Icons.faceid)
                }
            }
            .buttonStyle(.chjave)
            .disabled(work.isRunning)
            Button("Enter the passphrase") {
                work.forgetError()
                isAskingPassphrase = true
            }
            .buttonStyle(.textLink)
        }
    }

    private func faceID() async {
        await work.completes {
            do {
                try await vault.unlockWithFaceID()
            } catch let error as LAError where error.code == .userFallback {
                // Its "Enter the passphrase" button.
                isAskingPassphrase = true
            }
        }
    }

    private func enter() async {
        guard !passphrase.isEmpty else { return }
        if await work.completes({ try await vault.unlock(passphrase: passphrase) }) { passphrase = "" }
    }
}
