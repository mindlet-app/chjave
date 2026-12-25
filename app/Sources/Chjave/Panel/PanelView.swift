import ChjaveCore
import ChjaveKit
import SwiftUI

/// The content of the floating panel: a search field, the matching entries,
/// and a footer that says which keys do what.
struct PanelView: View {
    let model: PanelModel
    let vault: VaultModel
    let lock: LockModel

    var body: some View {
        VStack(spacing: 0) {
            PanelSearchField(model: model, total: vault.entries.count)
            Rule(strong: true)
            content
                .frame(height: Theme.listHeight, alignment: .top)
            Rule(strong: true)
            footer
        }
        .frame(width: Theme.panelWidth)
        .background(Color.paper)
        .border(Color.ink, width: 1)
        // The model searches in its own copy: it follows the vault's list.
        .onChange(of: vault.entries, initial: true) { _, entries in model.entries = entries }
    }

    @ViewBuilder
    private var content: some View {
        if let failure = model.failure {
            Message(failure)
        } else if let failure = vault.failure {
            Message(Failure(failure))
        } else if !vault.isLoaded {
            Color.clear
        } else if vault.entries.isEmpty {
            Message(label: .emptyStoreLabel, title: .emptyStoreTitle, detail: .emptyStoreDetail)
        } else if model.hits.isEmpty {
            Message(label: .emptyNoMatchLabel, title: .emptyNoMatchTitle(query: model.query), detail: .emptyNoMatchDetail)
        } else {
            PanelList(model: model)
        }
    }

    private var footer: some View {
        HStack(spacing: 16) {
            // The last one goes when a long sync state needs the room.
            WholeItems(spacing: 16) {
                KeyHint(key: "↵", action: .panelKeyCopy)
                KeyHint(key: "⌘↵", action: .panelKeyOtp)
                KeyHint(key: "⌘N", action: .panelKeyNew)
                KeyHint(key: "⌘O", action: .panelKeyOpen)
                KeyHint(key: "⌘D", action: .favoritesKey)
            }
            .clipped()
            if model.isWorking {
                SystemLabel(.panelWorking, color: .ink)
            } else {
                SyncIndicator(badge: vault.syncBadge, isLocked: lock.isLocked).fixedSize()
            }
        }
        .padding(.horizontal, Theme.margin)
        .frame(height: 36)
        .background(Color.surface)
    }
}

/// The field, and how many entries it leaves.
private struct PanelSearchField: View {
    @Bindable var model: PanelModel
    let total: Int
    @FocusState private var isSearching: Bool

    var body: some View {
        HStack(spacing: 12) {
            Text(verbatim: "›")
                .font(Theme.mono(18))
                .foregroundStyle(Color.ink)
            TextField(text: $model.query, prompt: Text(.panelSearchPlaceholder).foregroundStyle(Color.secondaryInk)) {
                Text(.panelSearchPlaceholder)
            }
            .textFieldStyle(.plain)
            .font(Theme.sans(17, weight: .medium))
            .foregroundStyle(Color.ink)
            .tint(Color.ink)
            .autocorrectionDisabled()
            .focused($isSearching)
            SystemLabel(verbatim: model.query.isEmpty ? "chjave" : "\(model.hits.count) / \(total)")
            Mark()
        }
        .padding(.horizontal, Theme.margin)
        .frame(height: 56)
        .onAppear { isSearching = true }
    }
}

/// The matching entries. Only the lines in sight exist, and only they read
/// the selection: an arrow draws a few lines again, never the whole list.
private struct PanelList: View {
    let model: PanelModel

    var body: some View {
        ScrollViewReader { scroll in
            ScrollView {
                LazyVStack(spacing: 0) {
                    ForEach(Array(model.hits.enumerated()), id: \.element.entry.path) { index, hit in
                        PanelLine(index: index, hit: hit, model: model)
                    }
                }
            }
            .scrollIndicators(.never)
            .background { SelectionFollower(model: model, scroll: scroll) }
        }
    }
}

/// Keeps the selected line in sight. A view of its own, since reading the
/// selection in the list would draw the list again.
private struct SelectionFollower: View {
    let model: PanelModel
    let scroll: ScrollViewProxy

    var body: some View {
        Color.clear.onChange(of: model.selection) {
            if let path = model.selectedEntry?.path { scroll.scrollTo(path) }
        }
    }
}

/// A line of the list and the rule above it.
private struct PanelLine: View {
    let index: Int
    let hit: SearchHit
    let model: PanelModel

    var body: some View {
        let isSelected = index == model.selection
        VStack(spacing: 0) {
            if index > 0 {
                // No rule against the selected line: its colour is the edge.
                Rule()
                    .padding(.horizontal, Theme.margin)
                    .opacity(isSelected || index - 1 == model.selection ? 0 : 1)
            }
            EntryRow(number: index + 1, hit: hit, isSelected: isSelected, showsLastUse: model.query.isEmpty) {
                model.onToggleFavorite(hit.entry)
            }
            .contentShape(Rectangle())
            .onTapGesture { model.select(index) }
        }
    }
}

/// An entry in the list: its number, its name, then its folder in full.
/// Ten entries can be called "lettermint": the folder says which is which.
/// The letters found by the search are bold and underlined, in both.
private struct EntryRow: View {
    let number: Int
    let hit: SearchHit
    let isSelected: Bool
    /// Shows when the entry was last used, for the list sorted by use.
    var showsLastUse = false
    let toggleFavorite: () -> Void
    @State private var isHovered = false

    var body: some View {
        HStack(spacing: 12) {
            // A star in place of the number: a favorite, or an entry the
            // pointer is on, that a click pins.
            Button(action: toggleFavorite) {
                Group {
                    if hit.entry.isFavorite || isHovered {
                        FavoriteStar(isOn: hit.entry.isFavorite, size: 12).foregroundStyle(quiet)
                    } else {
                        SystemLabel(verbatim: String(format: "%02d", number), color: quiet)
                    }
                }
                .frame(width: 22, height: Theme.rowHeight, alignment: .leading)
                .contentShape(Rectangle())
            }
            .buttonStyle(PressedStyle())
            .help(Text(hit.entry.isFavorite ? .favoritesRemove : .favoritesAdd))
            Text(marked(hit.entry.name, found: hit.namePositions, bold: Theme.sans(14, weight: .bold)))
                .font(Theme.sans(14, weight: isSelected ? .semibold : .medium))
                .foregroundStyle(isSelected ? Color.onHighlight : Color.ink)
                .lineLimit(1)
                .layoutPriority(1)
            Text(marked(hit.entry.folder, found: hit.folderPositions, bold: Theme.sans(13, weight: .bold)))
                .font(Theme.sans(13))
                .foregroundStyle(quiet)
                .lineLimit(1)
                .truncationMode(.head)
            Spacer(minLength: 0)
            if showsLastUse, let lastUsed = hit.entry.lastUsed {
                SystemLabel(verbatim: Formats.ago(lastUsed), color: quiet)
            }
            if hit.entry.hasOtp == true {
                Tag(text: .tagOtp, color: isSelected ? .onHighlight : nil)
            }
            if isSelected {
                KeyCap(key: "↵", solid: true)
            }
        }
        .padding(.horizontal, Theme.margin)
        .frame(height: Theme.rowHeight)
        .background(isSelected ? Color.highlight : Color.clear)
        .onHover { isHovered = $0 }
    }

    private var quiet: Color {
        isSelected ? .onHighlight : .secondaryInk
    }

    /// `text`, with the letters found by the search standing out. The core
    /// counts positions in Unicode scalars, hence `unicodeScalars`.
    private func marked(_ text: String, found: [UInt32], bold: Font) -> AttributedString {
        // A folder in a folder: " / " breathes more than "/".
        func piece(_ scalars: Substring.UnicodeScalarView) -> AttributedString {
            AttributedString(String(scalars).replacing("/", with: " / "))
        }
        let scalars = Substring(text).unicodeScalars
        var result = AttributedString()
        var plain = scalars.startIndex
        for position in found.sorted() {
            guard let index = scalars.index(scalars.startIndex, offsetBy: Int(position), limitedBy: scalars.endIndex),
                index < scalars.endIndex, index >= plain
            else { continue }
            let next = scalars.index(after: index)
            var letter = piece(scalars[index..<next])
            letter.font = bold
            letter.foregroundColor = isSelected ? .onHighlight : .ink
            letter.underlineStyle = .single
            result += piece(scalars[plain..<index]) + letter
            plain = next
        }
        return result + piece(scalars[plain...])
    }
}
