import ChjaveCore
import SwiftUI

/// The content of the floating panel: a search field, the matching entries,
/// and a footer that says which keys do what.
struct PanelView: View {
    @Bindable var store: StoreModel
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
    }

    private var header: some View {
        HStack(spacing: 12) {
            Text(verbatim: "›")
                .font(Theme.mono(18))
                .foregroundStyle(Color.ink)
            TextField(text: $store.query, prompt: Text("Search an entry").foregroundStyle(Color.secondaryInk)) {
                Text("Search an entry")
            }
            .textFieldStyle(.plain)
            .font(Theme.sans(17, weight: .medium))
            .foregroundStyle(Color.ink)
            .tint(Color.ink)
            .autocorrectionDisabled()
            .focused($isSearching)
            SystemLabel(verbatim: store.query.isEmpty ? "chjave" : "\(store.hits.count) / \(store.entries.count)")
            Mark()
        }
        .padding(.horizontal, Theme.margin)
        .frame(height: 56)
    }

    @ViewBuilder
    private var content: some View {
        if let failure = store.failure {
            Message(label: "error", title: Text("The password store cannot be read."), detail: Text(verbatim: failure))
        } else if !store.isLoaded {
            Color.clear
        } else if store.entries.isEmpty {
            Message(
                label: "empty store", title: Text("Your password store is empty."),
                detail: Text("Add an entry with pass, it will show up here."))
        } else if store.hits.isEmpty {
            Message(
                label: "no entry", title: Text("Nothing matches “\(store.query)”."),
                detail: Text("Check the spelling."))
        } else {
            list
        }
    }

    private var list: some View {
        ScrollViewReader { scroll in
            ScrollView {
                VStack(spacing: 0) {
                    ForEach(Array(store.hits.enumerated()), id: \.element.entry.path) { index, hit in
                        if index > 0 {
                            // No line against the selected row: its colour is the edge.
                            Rule()
                                .padding(.horizontal, Theme.margin)
                                .opacity(index == store.selection || index - 1 == store.selection ? 0 : 1)
                        }
                        EntryRow(number: index + 1, hit: hit, isSelected: index == store.selection)
                            .id(hit.entry.path)
                            .contentShape(Rectangle())
                            .onTapGesture { store.select(index) }
                    }
                }
            }
            .scrollIndicators(.never)
            .onChange(of: store.selection) { _, selection in
                guard store.hits.indices.contains(selection) else { return }
                scroll.scrollTo(store.hits[selection].entry.path)
            }
        }
    }

    private var footer: some View {
        HStack(spacing: 16) {
            KeyHint(key: "↑↓", action: "navigate")
            KeyHint(key: "ESC", action: "close")
            Spacer()
            SystemLabel(verbatim: storePath)
        }
        .padding(.horizontal, Theme.margin)
        .frame(height: 36)
        .background(Color.surface)
    }

    /// The store's location, with the home folder shortened to "~".
    private var storePath: String {
        let home = FileManager.default.homeDirectoryForCurrentUser.path(percentEncoded: false)
        let path = store.storeURL.path(percentEncoded: false)
        return path.hasPrefix(home) ? "~/" + path.dropFirst(home.count) : path
    }
}

/// One line of the list: its number, its folder, its name.
/// The letters found by the search are bold and underlined.
struct EntryRow: View {
    let number: Int
    let hit: SearchHit
    let isSelected: Bool

    var body: some View {
        HStack(spacing: 12) {
            SystemLabel(verbatim: String(format: "%02d", number), color: quiet)
                .frame(width: 22, alignment: .leading)
            SystemLabel(verbatim: hit.entry.folder, color: quiet)
                .frame(width: 84, alignment: .leading)
            Text(name)
                .font(Theme.sans(14, weight: isSelected ? .semibold : .medium))
                .foregroundStyle(isSelected ? Color.onHighlight : Color.ink)
                .lineLimit(1)
            Spacer()
        }
        .padding(.horizontal, Theme.margin)
        .frame(height: Theme.rowHeight)
        .background(isSelected ? Color.highlight : Color.clear)
    }

    private var quiet: Color {
        isSelected ? .onHighlight : .secondaryInk
    }

    /// The name, one piece per character, so found letters can stand out.
    /// The core counts positions in Unicode scalars, hence `unicodeScalars`.
    private var name: AttributedString {
        let found = Set(hit.namePositions)
        var result = AttributedString()
        for (position, scalar) in hit.entry.name.unicodeScalars.enumerated() {
            var piece = AttributedString(String(scalar))
            if found.contains(UInt32(position)) {
                piece.font = Theme.sans(14, weight: .bold)
                piece.underlineStyle = .single
            }
            result.append(piece)
        }
        return result
    }
}

/// A full-height message when there is no list to show.
private struct Message: View {
    let label: LocalizedStringKey
    let title: Text
    let detail: Text

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            SystemLabel(label)
            title
                .font(Theme.sans(20, weight: .medium))
                .foregroundStyle(Color.ink)
            detail
                .font(Theme.sans(14))
                .foregroundStyle(Color.secondaryInk)
                .lineSpacing(4)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.horizontal, Theme.margin)
        .padding(.vertical, 36)
    }
}
