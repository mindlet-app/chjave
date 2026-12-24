import ChjaveCore
import SwiftUI

/// A space, apart from its entries: who reads it, its repository, and the
/// way out.
struct SpaceView: View {
    @Environment(VaultModel.self) private var vault
    @Environment(\.dismiss) private var dismiss
    let space: String

    @State private var people: [Person] = []
    @State private var isConfirmingLeave = false
    @State private var isLeaving = false
    @State private var failure: String?
    /// The repository did not say it has everything. The person was told
    /// what that means, and may still leave.
    @State private var canLeaveAnyway = false
    /// Some changes are on this iPhone only, and Chjave knows it.
    @State private var isUnsent = false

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
                            Text(verbatim: person.key == nil ? LockedView.short(person.recipient) : person.name)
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
                    LabeledContent("State") { SpaceState(space: space) }
                    if case .failed(let error) = vault.activity(of: space) {
                        Text(describe(error))
                            .font(.inter(14))
                            .foregroundStyle(.danger)
                    }
                    if let key = vault.login(of: space)?.publicKey {
                        ShareLink("Share its SSH key", item: key)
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
                        if isLeaving {
                            ProgressView()
                        } else {
                            Text(canLeaveAnyway ? "Take it off anyway" : "Take it off this iPhone")
                        }
                    }
                    .disabled(isLeaving)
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
                        .disabled(isLeaving)
                }
            }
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
        }
        .interactiveDismissDisabled(isLeaving)
        .task { people = (try? await vault.sharing(of: space))?.people ?? [] }
    }

    private func leave() async {
        failure = nil
        isLeaving = true
        defer { isLeaving = false }
        do {
            try await vault.leaveSpace(space, anyway: canLeaveAnyway)
            dismiss()
        } catch {
            if case VaultError.Unsent = error {
                isUnsent = true
                failure = String(localized: "Some changes of this space were not sent: they would be lost. Sync first.")
            } else {
                isUnsent = false
                failure = describe(error)
            }
            canLeaveAnyway = true
        }
    }
}
