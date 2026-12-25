import ChjaveKit
import SwiftUI

/// Step 3: the passphrase, typed once. The iPhone keeps it in its keychain,
/// and only your face releases it.
struct UnlockStep: View {
    @Bindable var setup: SetupModel

    var body: some View {
        StepTitle(
            title: "Open with Face ID.",
            text: "Type your passphrase once. The iPhone keeps it in its keychain, and only your face releases it."
        )
        SetupField(label: "Passphrase of the key", prompt: "Passphrase", text: $setup.passphrase, secure: true)
            .submitLabel(.go)
            .onSubmit { Task { await setup.unlock() } }
        if let key = setup.key {
            HStack(spacing: 8) {
                Icon(.Icons.key, size: 14)
                    .foregroundStyle(.ink)
                Text(verbatim: Fingerprint.short(key.fingerprint))
                    .font(.mono(12, weight: .medium))
                    .foregroundStyle(.ink)
                Text(verbatim: key.userId)
                    .font(.inter(14))
                    .foregroundStyle(.secondaryInk)
                    .lineLimit(1)
                    .truncationMode(.middle)
            }
        }
        Toggle(isOn: $setup.useFaceID) {
            VStack(alignment: .leading, spacing: 2) {
                Text("Unlock with Face ID")
                    .font(.inter(17))
                    .foregroundStyle(.ink)
                Text("Otherwise, the passphrase each time.")
                    .font(.inter(15))
                    .foregroundStyle(.secondaryInk)
            }
        }
        .tint(.highlight)
        Button {
            Task { await setup.unlock() }
        } label: {
            if setup.isWorking { ProgressView() } else { Text("Open the key") }
        }
        .buttonStyle(.chjave)
        .disabled(setup.passphrase.isEmpty || setup.isWorking)
    }
}
