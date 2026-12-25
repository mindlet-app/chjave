import ChjaveCore
import ChjaveKit
import SwiftUI

/// A space, apart from its entries: who reads it, its repository, and the
/// way out.
struct SpaceView: View {
    @Environment(PhoneVault.self) private var vault
    @Environment(\.dismiss) private var dismiss
    let space: String

    @State private var people: [Person] = []
    @State private var isConfirmingLeave = false
    @State private var leaving = Work()
    /// The repository did not say it has everything. The person was told
    /// what that means, and may still leave.
    @State private var canLeaveAnyway = false
    /// The SSH key it is reached with, to share again. Read once: it asks the
    /// keychain.
    @State private var sshKey: String?

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    ForEach(people, id: \.recipient) { person in
                        LabeledContent {
                            if person.isMine {
                                SystemLabel("You")
                            } else if person.key == nil {
                                SystemLabel("Key to check", color: .warning)
                            }
                        } label: {
                            Text(verbatim: person.key == nil ? person.shortId : person.name)
                        }
                    }
                } header: {
                    SystemLabel("Who can read it")
                } footer: {
                    Text("Whoever reaches the repository sees the names of the entries. Only these people read what they hold.")
                }

                Section {
                    if let remote = vault.status(of: space)?.remoteUrl {
                        LabeledContent("Remote") {
                            Text(verbatim: remote)
                                .font(.mono(12, weight: .regular))
                                .lineLimit(1)
                                .truncationMode(.middle)
                        }
                    }
                    LabeledContent("State") { SyncState(space: space, showsAge: true) }
                    if let failure = vault.activity(of: space).failure {
                        Text(failure)
                            .font(.inter(14))
                            .foregroundStyle(.danger)
                    }
                    if let sshKey {
                        ShareLink("Share its SSH key", item: sshKey)
                    }
                } header: {
                    SystemLabel("Repository")
                }

                Section {
                    if let failure {
                        Text(failure)
                            .font(.inter(14))
                            .foregroundStyle(.danger)
                    }
                    Button(role: .destructive) {
                        isConfirmingLeave = true
                    } label: {
                        if leaving.isRunning {
                            ProgressView()
                        } else {
                            Text(canLeaveAnyway ? "Take it off anyway" : "Take it off this iPhone")
                        }
                    }
                    .disabled(leaving.isRunning)
                    // On the button: the question opens from where it is shown.
                    .confirmationDialog("Take \(space) off this iPhone?", isPresented: $isConfirmingLeave, titleVisibility: .visible) {
                        Button(canLeaveAnyway ? "Take it off anyway" : "Take it off", role: .destructive) { Task { await leave() } }
                    } message: {
                        if isUnsent {
                            Text("The changes that were not sent are on this iPhone only: they are lost.")
                        } else if canLeaveAnyway {
                            Text("Nobody knows what the repository keeps. What only this iPhone has of its \(vault.entryCount(in: space)) entries is lost.")
                        } else {
                            Text("Its \(vault.entryCount(in: space)) entries leave this iPhone. The others keep them.")
                        }
                    }
                } footer: {
                    Text("The space leaves this iPhone. The repository and the others keep everything, and you can join again.")
                }
            }
            .font(.inter(17))
            .scrollContentBackground(.hidden)
            .background(Color.paper)
            .navigationTitle(Text(verbatim: space))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    Button("Done") { dismiss() }
                        .disabled(leaving.isRunning)
                }
            }
        }
        .interactiveDismissDisabled(leaving.isRunning)
        .task {
            sshKey = vault.login(of: space)?.publicKey
            people = (try? await vault.sharing(of: space))?.people ?? []
        }
    }

    /// Some changes are on this iPhone only, and Chjave knows it.
    private var isUnsent: Bool {
        if case VaultError.Unsent? = leaving.error as? VaultError { true } else { false }
    }

    private var failure: String? {
        isUnsent
            ? String(localized: "Some changes of this space were not sent: they would be lost. Sync first.")
            : leaving.failure
    }

    private func leave() async {
        if await leaving.completes({ try await vault.takeOff(space, anyway: canLeaveAnyway) }) {
            dismiss()
        } else {
            canLeaveAnyway = leaving.error != nil
        }
    }
}
