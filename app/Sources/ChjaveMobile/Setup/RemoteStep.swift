import SwiftUI

/// Step 1: the Git address of the store, and the SSH key this iPhone made
/// for itself, to add to the repository.
struct RemoteStep: View {
    @Bindable var setup: SetupModel

    var body: some View {
        StepTitle(
            title: "Where is your vault?",
            text: "Chjave reads the same Git repository as your Mac. Nothing else to install, no account to create."
        )
        SetupField(label: "Address of the repository", prompt: "git@github.com:you/password-store.git", text: $setup.remoteURL)
            .keyboardType(.URL)
            .submitLabel(.go)
            .onSubmit { Task { await setup.clone() } }
        if setup.isHTTPS {
            SetupField(label: "Login", prompt: "Your login on the host", text: $setup.httpsUser)
            SetupField(label: "Token", prompt: "A token with read and write access", text: $setup.httpsToken, secure: true)
        } else if let key = setup.sshKey {
            VStack(alignment: .leading, spacing: 8) {
                SystemLabel("SSH key of this iPhone")
                HStack(spacing: 4) {
                    Text(verbatim: key.publicKey)
                        .font(.mono(13, weight: .regular))
                        .foregroundStyle(.ink)
                        .lineLimit(1)
                        .truncationMode(.middle)
                    Spacer(minLength: 4)
                    ShareLink(item: key.publicKey) {
                        Icon(.Icons.exportFile)
                            .foregroundStyle(.ink)
                            .frame(width: 40, height: 40)
                    }
                    .accessibilityLabel(Text("Share the public key"))
                    IconButton(icon: .Icons.copy, label: "Copy the public key", bordered: false) {
                        UIPasteboard.general.string = key.publicKey
                    }
                }
                .padding(.leading, 12)
                .background(Color.surface)
                .border(Color.hairline, width: 1)
                // Base64: its case matters, so no capitals here.
                Text(verbatim: key.fingerprint)
                    .font(.mono(11))
                    .foregroundStyle(.tertiaryInk)
                    .lineLimit(1)
                    .truncationMode(.middle)
                Text("Made here, its private half never leaves this iPhone. Add the public half to your repository as a deploy key, with write access: on GitHub, Settings › Deploy keys.")
                    .font(.inter(15))
                    .foregroundStyle(.secondaryInk)
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
        Button {
            Task { await setup.clone() }
        } label: {
            if setup.isWorking {
                ProgressView()
            } else {
                Label {
                    Text("Fetch the vault")
                } icon: {
                    Icon(.Icons.importFile)
                }
            }
        }
        .buttonStyle(.chjave)
        .disabled(setup.remoteURL.trimmingCharacters(in: .whitespaces).isEmpty || setup.isWorking)
        .onAppear { setup.prepareSSHKey() }
    }
}
