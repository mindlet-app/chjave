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
            PublicKeyBox(
                title: "SSH key of this iPhone",
                key: key.publicKey,
                fingerprint: key.fingerprint,
                text: "Made here, its private half never leaves this iPhone. Add the public half to your repository as a deploy key, with write access: on GitHub, Settings › Deploy keys."
            )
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
