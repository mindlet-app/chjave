import ChjaveCore
import SwiftUI

/// Joining a space, in one sheet: its address, the key of this iPhone to add
/// to the repository, then what is left to do, which is a phone call.
struct JoinSpaceView: View {
    @Environment(\.dismiss) private var dismiss
    @Environment(VaultModel.self) private var vault
    @State private var join: JoinSpaceModel

    init(vault: VaultModel, name: String = "") {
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
        StepTitle(
            title: "Which space do you join?",
            text: "Someone shares a folder with you. It comes into your vault beside your own folders, and stays separate from them."
        )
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
                text: "Give it to the person who shares the space: they add it to the repository as a deploy key, with write access. Each space has its own: GitHub takes a key on one repository only."
            )
        }
        SetupField(label: "Its name here", prompt: "team", text: Binding { join.name } set: { join.nameFolder($0) })
        if let problem = join.problem {
            Notice(text: words(for: problem), kind: .danger)
        }
        Notice(text: String(localized: "Your public key goes in the space. Someone who is already in it checks it with you, then you can read."))
        if let failure = join.failure {
            Notice(text: failure, kind: .danger)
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
            StepTitle(
                title: "The space is here.",
                text: "Your key was already in it: you can read everything it holds."
            )
        }
        if case .failed(let error) = vault.activity(of: folder) {
            Notice(text: String(localized: "Your request did not leave this iPhone yet.") + " " + describe(error), kind: .danger)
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
            text: "You see the names, not the secrets yet. Your request waits in their Chjave: read them this fingerprint aloud, they compare it with what they see."
        )
        FingerprintBox(title: "Fingerprint of your key", fingerprint: key.fingerprint)
        Text("A message would prove nothing: only your voice does. Once they accept, sync: the space opens.")
            .font(.inter(15))
            .foregroundStyle(.secondaryInk)
            .fixedSize(horizontal: false, vertical: true)
    }
}

/// The whole fingerprint of a key, in groups of four, as people read it to
/// each other.
struct FingerprintBox: View {
    let title: LocalizedStringKey
    let fingerprint: String

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            SystemLabel(title)
            VStack(alignment: .leading, spacing: 6) {
                ForEach(Array(Self.lines(of: fingerprint).enumerated()), id: \.offset) { _, line in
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

    /// Two lines of five groups of four, as the Mac shows them: both people
    /// look at the same shape.
    static func lines(of fingerprint: String) -> [String] {
        let characters = Array(fingerprint.uppercased().filter { !$0.isWhitespace })
        let groups = stride(from: 0, to: characters.count, by: 4).map {
            String(characters[$0..<min($0 + 4, characters.count)])
        }
        return stride(from: 0, to: groups.count, by: 5).map {
            groups[$0..<min($0 + 5, groups.count)].joined(separator: " ")
        }
    }
}
