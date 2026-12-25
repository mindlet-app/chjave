import ChjaveCore
import ChjaveKit
import SwiftUI

/// What a line of `SpaceKeysSection` opens.
enum KeyQuestion: Identifiable {
    /// Your key, to read aloud.
    case yours
    /// The key of someone, which its owner reads to you.
    case theirs(KeyOffer, isReader: Bool)

    var id: String {
        switch self {
        case .yours: ""
        case .theirs(let offer, _): offer.key.fingerprint
        }
    }
}

/// What waits in a space, on top of its entries: your key to read aloud,
/// someone who asks to read, a key to check before you can write.
struct SpaceKeysSection: View {
    @Environment(PhoneVault.self) private var vault
    let space: String
    /// The list shows the sheet: a section of it cannot.
    @Binding var question: KeyQuestion?

    var body: some View {
        if let keys = vault.spaceKeys[space], keys.asks > 0 {
            Section {
                if keys.yoursWaiting != nil {
                    AlertRow(
                        icon: .Icons.key, title: "You see the names, not the secrets yet.",
                        detail: "Someone in the space has to check your key: call them."
                    ) { question = .yours }
                }
                ForEach(keys.requests, id: \.key.fingerprint) { offer in
                    AlertRow(
                        icon: .Icons.key, title: "\(name(offer)) asks to read this space.",
                        detail: "Check their key with them first."
                    ) { question = .theirs(offer, isReader: false) }
                }
                ForEach(keys.toCheck, id: \.key.fingerprint) { offer in
                    AlertRow(
                        icon: .Icons.key, title: "The key of \(name(offer)) is to be checked.",
                        detail: "Once, with them. Then you can write here."
                    ) { question = .theirs(offer, isReader: true) }
                }
            }
        }
    }

    private func name(_ offer: KeyOffer) -> String {
        Identity.name(of: offer.key.userId)
    }
}

/// The waiting screen, opened again from the space.
struct WaitingSheet: View {
    @Environment(PhoneVault.self) private var vault
    @Environment(\.dismiss) private var dismiss
    let space: String

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 20) {
                    if let key = vault.waitingKey(in: space) {
                        WaitingView(key: key)
                    }
                }
                .padding(20)
            }
            .background(Color.paper)
            .navigationTitle(Text(verbatim: space))
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .confirmationAction) {
                    Button("Done") { dismiss() }
                }
            }
        }
        // Accepted while the sheet was open: there is nothing to read aloud.
        .onChange(of: vault.waitingKey(in: space) == nil) { _, accepted in
            if accepted { dismiss() }
        }
    }
}

extension SpaceKeys {
    /// How many keys of the space ask for something.
    var asks: Int { waiting + (yoursWaiting == nil ? 0 : 1) }
}
