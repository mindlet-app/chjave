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
        AddressField(setup: setup)
        if setup.isHTTPS {
            SetupField(label: "Login", prompt: "Your login on the host", text: $setup.httpsUser)
            SetupField(label: "Token", prompt: "A token with read and write access", text: $setup.httpsToken, secure: true)
        } else if let key = setup.sshKey {
            PublicKeyBox(
                title: "SSH key of this iPhone",
                key: key.publicKey,
                fingerprint: key.fingerprint,
                text: whereItGoes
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
        .disabled(setup.remoteURL.isEmpty || setup.isWorking)
        .onAppear { setup.prepareSSHKey() }
    }

    /// What to do with the key, and where on the host that was chosen.
    private var whereItGoes: LocalizedStringKey {
        if setup.hadSSHKey {
            "If your repository does not have it yet, add it as a deploy key, with write access."
        } else if let place = setup.host.deployKeysPlace {
            "Add it to your repository, in \(place), with write access."
        } else {
            "Add it to your repository as a deploy key, with write access."
        }
    }
}

/// The address of the store. Its start is a menu, the host: on the usual
/// ones, only the owner and the repository are left to type.
private struct AddressField: View {
    @Bindable var setup: SetupModel
    @Environment(\.dynamicTypeSize) private var typeSize

    var body: some View {
        // With very large text, the host goes above what is typed.
        let layout = typeSize.isAccessibilitySize
            ? AnyLayout(VStackLayout(alignment: .leading, spacing: 0))
            : AnyLayout(HStackLayout(spacing: 0))
        VStack(alignment: .leading, spacing: 8) {
            SystemLabel("Address of the repository")
            layout {
                hostMenu
                TextField(text: $setup.typedAddress, prompt: prompt) {
                    Text("Address of the repository")
                }
                .foregroundStyle(.ink)
                .keyboardType(.URL)
                .textInputAutocapitalization(.never)
                .autocorrectionDisabled()
                .submitLabel(.go)
                .onSubmit { Task { await setup.clone() } }
                .frame(minHeight: 48)
            }
            .font(.mono(15, weight: .regular, relativeTo: .body))
            .padding(.horizontal, 12)
            .background(Color.surface)
            .border(Color.hairline, width: 1)
        }
        .onChange(of: setup.typedAddress) { setup.recognizeAddress() }
    }

    private var hostMenu: some View {
        Menu {
            // Inline, the picker ticks the host in use.
            Picker("Host", selection: Binding { setup.host } set: { setup.choose($0) }) {
                ForEach(GitHost.allCases) { host in
                    if let name = host.name {
                        Text(verbatim: name).tag(host)
                    } else {
                        Text("Another address (Gitea, HTTPS…)").tag(host)
                    }
                }
            }
            .pickerStyle(.inline)
        } label: {
            HStack(spacing: 3) {
                if let prefix = setup.host.prefix {
                    Text(verbatim: prefix)
                } else {
                    Icon(.Icons.globe)
                }
                Icon(.Icons.down, size: 12)
            }
            .foregroundStyle(.highlight)
            .lineLimit(1)
            .fixedSize()
            .padding(.trailing, 6)
            .frame(minHeight: 48)
            .contentShape(.rect)
        }
        .accessibilityLabel(Text("Host"))
        .accessibilityValue(setup.host.name.map { Text(verbatim: $0) } ?? Text("Another address (Gitea, HTTPS…)"))
    }

    /// Verbatim: read as Markdown, an address would turn into a blue link.
    private var prompt: Text {
        Text(verbatim: setup.host == .other
            ? String(localized: "git@example.com:you/password-store.git")
            : String(localized: "you/password-store"))
    }
}
