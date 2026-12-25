import ChjaveCore
import ChjaveKit
import SwiftUI

/// Joining a space, in one sheet: its address, the key of this iPhone to add
/// to the repository, then what is left to do, which is a phone call.
struct JoinSpaceView: View {
    @Environment(\.dismiss) private var dismiss
    @Environment(PhoneVault.self) private var vault
    @State private var join: JoinSpaceModel

    init(vault: PhoneVault, name: String = "") {
        _join = State(initialValue: JoinSpaceModel(vault: vault, name: name))
    }

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 20) {
                    if let folder = join.joined {
                        done(folder)
                    } else {
                        form
                    }
                }
                .padding(20)
            }
            .scrollDismissesKeyboard(.interactively)
            .background(Color.paper)
            .navigationTitle(join.joined == nil ? Text("Join a space") : Text(verbatim: join.joined ?? ""))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                if join.joined == nil {
                    ToolbarItem(placement: .cancellationAction) {
                        Button("Cancel", role: .cancel) { dismiss() }
                            .disabled(join.isWorking)
                    }
                }
            }
        }
        .interactiveDismissDisabled(join.isWorking)
        .onAppear { join.prepareSSHKey() }
    }

    // MARK: Before

    @ViewBuilder
    private var form: some View {
        StepTitle(title: "Which space do you join?")
        SetupField(label: "Address of the repository", prompt: "git@github.com:team/pass-team.git", text: $join.address)
            .keyboardType(.URL)
        if join.isHTTPS {
            SetupField(label: "Login", prompt: "Your login on the host", text: $join.user)
            SetupField(label: "Token", prompt: "A token with read and write access", text: $join.token, secure: true)
        } else if let key = join.sshKey {
            PublicKeyBox(
                title: "SSH key for this space",
                key: key.publicKey,
                fingerprint: key.fingerprint,
                text: join.hadSSHKey ? nil : "Send it to whoever shares the space, to add to the repository with write access."
            )
        }
        SetupField(label: "Its name here", prompt: "team", text: Binding { join.name } set: { join.nameFolder($0) })
        if let problem = join.problem {
            Notice(text: words(for: problem))
        }
        if let failure = join.failure {
            Notice(text: failure)
        }
        Button {
            Task { await join.confirm() }
        } label: {
            if join.isWorking { ProgressView() } else { Text("Join the space") }
        }
        .buttonStyle(.chjave)
        .disabled(!join.canConfirm)
    }

    private func words(for problem: JoinSpaceModel.Problem) -> String {
        switch problem {
        case .invalidName: String(localized: "This name cannot be used for a folder.")
        case .taken: String(localized: "Your vault already uses this name.")
        case .alreadyHere: String(localized: "This repository is already in your vault.")
        }
    }

    // MARK: After

    @ViewBuilder
    private func done(_ folder: String) -> some View {
        if let key = vault.waitingKey(in: folder) {
            WaitingView(key: key)
        } else {
            StepTitle(title: "The space is here.")
        }
        if let failure = vault.activity(of: folder).failure {
            Notice(text: String(localized: "Your request did not leave this iPhone yet.") + " " + failure)
        }
        Button("Done") { dismiss() }
            .buttonStyle(.chjave)
    }
}

/// You joined, and nobody checked your key yet: the names are here, the
/// secrets are not. What to read aloud is the largest text of the screen.
struct WaitingView: View {
    let key: KeyInfo

    var body: some View {
        StepTitle(
            title: "Now, call someone who is in the space.",
            text: "Read them this fingerprint aloud, then sync."
        )
        FingerprintBox(title: "Fingerprint of your key", lines: key.spoken)
    }
}

/// The whole fingerprint of a key, in groups of four, as people read it to
/// each other.
struct FingerprintBox: View {
    let title: LocalizedStringKey
    let lines: [String]

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            SystemLabel(title)
            VStack(alignment: .leading, spacing: 6) {
                ForEach(lines, id: \.self) { line in
                    Text(verbatim: line)
                        .font(.mono(21, weight: .medium, relativeTo: .title2))
                        .foregroundStyle(.ink)
                        .lineLimit(1)
                        .minimumScaleFactor(0.5)
                }
            }
            .textSelection(.enabled)
        }
        .padding(16)
        .frame(maxWidth: .infinity, alignment: .leading)
        .border(Color.ink, width: 1)
        .accessibilityElement(children: .combine)
    }
}
