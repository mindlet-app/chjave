import ChjaveCore
import SwiftUI

/// The content of the floating panel: a search field, the matching entries,
/// and a footer that says which keys do what.
struct PanelView: View {
    @Bindable var model: PanelModel
    let vault: VaultModel
    let lock: LockModel
    @FocusState private var isSearching: Bool

    var body: some View {
        VStack(spacing: 0) {
            header
            Rule(strong: true)
            content
                .frame(height: Theme.listHeight, alignment: .top)
            Rule(strong: true)
            footer
        }
        .frame(width: Theme.panelWidth)
        .background(Color.paper)
        .border(Color.ink, width: 1)
        .onAppear { isSearching = true }
        // The model searches in its own copy: it follows the vault's list.
        .onChange(of: vault.entries, initial: true) { _, entries in model.entries = entries }
    }

    private var header: some View {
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
            SystemLabel(verbatim: model.query.isEmpty ? "chjave" : "\(model.hits.count) / \(vault.entries.count)")
            Mark()
        }
        .padding(.horizontal, Theme.margin)
        .frame(height: 56)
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
            list
        }
    }

    private var list: some View {
        ScrollViewReader { scroll in
            ScrollView {
                VStack(spacing: 0) {
                    ForEach(Array(model.hits.enumerated()), id: \.element.entry.path) { index, hit in
                        if index > 0 {
                            // No line against the selected row: its colour is the edge.
                            Rule()
                                .padding(.horizontal, Theme.margin)
                                .opacity(index == model.selection || index - 1 == model.selection ? 0 : 1)
                        }
                        EntryRow(
                            number: index + 1, hit: hit, isSelected: index == model.selection,
                            showsLastUse: model.query.isEmpty, toggleFavorite: { model.onToggleFavorite(hit.entry) }
                        )
                        .id(hit.entry.path)
                        .contentShape(Rectangle())
                        .onTapGesture { model.select(index) }
                    }
                }
            }
            .scrollIndicators(.never)
            .onChange(of: model.selection) { _, selection in
                guard model.hits.indices.contains(selection) else { return }
                scroll.scrollTo(model.hits[selection].entry.path)
            }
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

/// One line of the list: its number, its name, then its folder in full.
/// Ten entries can be called "lettermint": the folder says which is which.
/// The letters found by the search are bold and underlined, in both.
struct EntryRow: View {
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
                SystemLabel(verbatim: Self.ago(lastUsed), color: quiet)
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

    /// `text`, one piece per character, so found letters can stand out.
    /// The core counts positions in Unicode scalars, hence `unicodeScalars`.
    private func marked(_ text: String, found: [UInt32], bold: Font) -> AttributedString {
        let found = Set(found)
        var result = AttributedString()
        for (position, scalar) in text.unicodeScalars.enumerated() {
            // A folder in a folder: " / " breathes more than "/".
            var piece = AttributedString(scalar == "/" ? " / " : String(scalar))
            if found.contains(UInt32(position)) {
                piece.font = bold
                piece.foregroundColor = isSelected ? .onHighlight : .ink
                piece.underlineStyle = .single
            }
            result.append(piece)
        }
        return result
    }

    /// "2 min. ago", in the system's language.
    static func ago(_ unixSeconds: UInt64) -> String {
        let date = Date(timeIntervalSince1970: TimeInterval(unixSeconds))
        // Under a minute, a count of seconds would only flicker.
        guard Date.now.timeIntervalSince(date) >= 60 else { return String(localized: .timeJustNow) }
        let formatter = RelativeDateTimeFormatter()
        // `.short` reads "2 min. ago"; the abbreviated style gives "-2 min" in French.
        formatter.unitsStyle = .short
        return formatter.localizedString(for: date, relativeTo: .now)
    }
}
