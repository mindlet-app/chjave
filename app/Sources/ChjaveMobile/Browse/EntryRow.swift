import ChjaveCore
import SwiftUI

/// One line of the list: the name, the whole folder in mono capitals, 2FA
/// when the entry has a code. The letters found by the search are underlined
/// in both: ten entries can have the same name, the folder says which is
/// which. A long press copies without opening; a swipe copies the password
/// or the code.
struct EntryRow: View {
    @Environment(VaultModel.self) private var vault
    @State private var failure: String?
    @State private var showsFailure = false
    let hit: SearchHit
    var showsFolder = true

    private var entry: Entry { hit.entry }

    var body: some View {
        HStack(spacing: 12) {
            VStack(alignment: .leading, spacing: 3) {
                marked(entry.name, found: hit.namePositions)
                    .font(.inter(17, weight: .semibold))
                    .foregroundStyle(.ink)
                    .lineLimit(1)
                if showsFolder, !entry.folder.isEmpty {
                    SystemLabel(text: marked(entry.folder, found: hit.folderPositions))
                        .truncationMode(.head)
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

    /// `text`, with the letters the search found underlined. The core counts
    /// positions in Unicode scalars, hence `unicodeScalars`.
    private func marked(_ text: String, found: [UInt32]) -> Text {
        guard !found.isEmpty else { return Text(verbatim: text) }
        let found = Set(found.map(Int.init))
        var styled = AttributedString(text)
        for (offset, index) in styled.unicodeScalars.indices.enumerated() where found.contains(offset) {
            let next = styled.unicodeScalars.index(after: index)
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
