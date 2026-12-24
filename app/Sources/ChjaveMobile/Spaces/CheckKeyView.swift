import ChjaveCore
import SwiftUI

/// The key of someone, found in a space: its fingerprint is read aloud by
/// its owner before anything is encrypted for it. That is the only step that
/// protects from a false key, so the button waits for it.
struct CheckKeyView: View {
    @Environment(VaultModel.self) private var vault
    @Environment(\.dismiss) private var dismiss
    let folder: String
    let offer: KeyOffer
    /// They read the space already; their key is only missing here.
    let isReader: Bool

    @State private var hasRead = false
    @State private var isWorking = false
    @State private var failure: String?

    private var name: String { VaultModel.author(of: offer.key.userId).name }
    private var count: Int { vault.entryCount(in: folder) }

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 20) {
                    VStack(alignment: .leading, spacing: 10) {
                        Text("Is this really the key of \(name)?")
                            .font(.inter(28, relativeTo: .largeTitle))
                            .foregroundStyle(.ink)
                            .accessibilityAddTraits(.isHeader)
                        Text(isReader
                            ? "\(name) reads this space already. With their key, you can write in it too: nothing is encrypted again."
                            : "\(name) joined the space and asks to read it.")
                            .font(.inter(16))
                            .foregroundStyle(.secondaryInk)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                    FingerprintBox(title: "Fingerprint of their key", fingerprint: offer.key.fingerprint)
                    Text("Call them, or meet, and have them read these 40 characters from their own device. A message or an email proves nothing.")
                        .font(.inter(16))
                        .foregroundStyle(.ink)
                        .fixedSize(horizontal: false, vertical: true)
                    Toggle(isOn: $hasRead) {
                        Text("Read aloud: every character matches.")
                            .font(.inter(17))
                            .foregroundStyle(.ink)
                    }
                    .tint(.highlight)
                    .disabled(isWorking)
                    if let failure {
                        Notice(text: failure, kind: .danger)
                    }
                    Button {
                        Task { await accept() }
                    } label: {
                        if isWorking {
                            ProgressView()
                        } else if isReader {
                            Text("Keep this key")
                        } else {
                            Text("Let \(name) read \(count) entries")
                        }
                    }
                    .buttonStyle(.chjave)
                    .disabled(!hasRead || isWorking)
                }
                .padding(20)
            }
            .background(Color.paper)
            .navigationTitle(Text(verbatim: folder))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Later", role: .cancel) { dismiss() }
                        .disabled(isWorking)
                }
            }
        }
        .interactiveDismissDisabled(isWorking)
    }

    private func accept() async {
        failure = nil
        isWorking = true
        defer { isWorking = false }
        do {
            _ = try await vault.addPerson(offer, to: folder)
            dismiss()
        } catch {
            failure = describe(error)
        }
    }
}
