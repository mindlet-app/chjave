import SwiftUI

/// The vault, closed. Face ID starts on its own; the passphrase is the way
/// back when it fails. Nothing of the store shows before.
struct LockedView: View {
    @Environment(VaultModel.self) private var vault
    @State private var isAskingPassphrase = false
    @State private var passphrase = ""
    @State private var isWorking = false
    @State private var failure: String?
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
                SystemLabel(verbatim: Self.short(key.fingerprint), color: .tertiaryInk)
                    .padding(.top, 2)
            }
            Spacer()
            if isAskingPassphrase {
                passphraseField
            } else if let failure {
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
            if vault.canUseFaceID { await faceID() } else { isAskingPassphrase = true }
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
            if let failure {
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
                if isWorking { ProgressView() } else { Text("Unlock") }
            }
            .buttonStyle(.chjave)
            .disabled(passphrase.isEmpty || isWorking)
            if vault.canUseFaceID {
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
            .disabled(isWorking)
            Button("Enter the passphrase") {
                failure = nil
                isAskingPassphrase = true
            }
            .buttonStyle(.textLink)
        }
    }

    private func faceID() async {
        failure = nil
        isWorking = true
        defer { isWorking = false }
        do {
            try await vault.unlockWithFaceID()
        } catch {
            failure = describe(error)
        }
    }

    private func enter() async {
        guard !passphrase.isEmpty else { return }
        failure = nil
        isWorking = true
        defer { isWorking = false }
        do {
            try await vault.unlock(passphrase: passphrase)
            passphrase = ""
        } catch {
            failure = describe(error)
        }
    }

    /// The last 16 digits of a fingerprint, by groups of four.
    static func short(_ fingerprint: String) -> String {
        let tail = fingerprint.suffix(16)
        return stride(from: 0, to: tail.count, by: 4).map { start in
            let from = tail.index(tail.startIndex, offsetBy: start)
            return String(tail[from..<tail.index(from, offsetBy: min(4, tail.count - start))])
        }.joined(separator: " ")
    }
}
