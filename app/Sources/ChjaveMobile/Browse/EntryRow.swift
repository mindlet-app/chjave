import ChjaveCore
import SwiftUI

/// One line of the list: the name, the letters found underlined, the folder
/// in mono capitals, 2FA when the entry has a code. A long press copies
/// without opening; a swipe copies the password or the code.
struct EntryRow: View {
    @Environment(VaultModel.self) private var vault
    @State private var failure: String?
    @State private var showsFailure = false
    let entry: Entry
    var positions: [UInt32] = []
    var showsFolder = true

    var body: some View {
        HStack(spacing: 12) {
            VStack(alignment: .leading, spacing: 3) {
                name
                    .font(.inter(17, weight: .semibold))
                    .foregroundStyle(.ink)
                    .lineLimit(1)
                if showsFolder, !entry.folder.isEmpty {
                    SystemLabel(verbatim: entry.folder)
                }
            }
            Spacer(minLength: 8)
            if entry.hasOtp == true {
                Tag(text: "2FA")
            }
        }
        .padding(.vertical, 6)
        .contentShape(.rect)
        .contextMenu {
            Button("Copy the password", image: .Icons.copy) { copy(.password) }
            if entry.hasOtp != false {
                Button("Copy the 2FA code", image: .Icons.clock) { copy(.code) }
            }
            Button("Copy the username", image: .Icons.user) { copy(.username) }
        }
        .swipeActions(edge: .trailing, allowsFullSwipe: true) {
            Button("Password", image: .Icons.copy) { copy(.password) }
                .tint(.ink)
            if entry.hasOtp == true {
                Button("Code", image: .Icons.clock) { copy(.code) }
                    .tint(.highlight)
            }
        }
        .alert("Not copied", isPresented: $showsFailure, presenting: failure) { _ in
            Button("OK", role: .cancel) {}
        } message: { failure in
            Text(failure)
        }
    }

    /// The name, with the letters the search found underlined.
    private var name: Text {
        guard !positions.isEmpty else { return Text(verbatim: entry.name) }
        var styled = AttributedString(entry.name)
        let found = Set(positions.map(Int.init))
        for (offset, index) in styled.characters.indices.enumerated() where found.contains(offset) {
            let next = styled.characters.index(after: index)
            styled[index..<next].underlineStyle = .single
        }
        return Text(styled)
    }

    private func copy(_ kind: CopyNotice.Kind) {
        Task {
            do {
                try await vault.copy(kind, of: entry.path)
            } catch {
                failure = describe(error)
                showsFailure = true
            }
        }
    }
}
