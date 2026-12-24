import ChjaveCore
import SwiftUI

/// The middle column: the entries of the view chosen in the sidebar.
///
/// One line carries the accent: the one the keys act on. In the two-factor view each
/// line shows its code, live.
struct EntryListView: View {
    @Environment(\.listWidth) private var width
    @Bindable var model: ManagerModel
    @FocusState private var isFiltering: Bool


    var body: some View {
        VStack(spacing: 0) {
            header
            Rule()
            if model.section == .otp {
                // One countdown for the whole list: codes of 30 seconds all
                // turn together.
                TimelineView(.periodic(from: .now, by: 1)) { timeline in
                    VStack(spacing: 0) {
                        CodesClock(now: timeline.date)
                        Rule()
                        content(now: timeline.date)
                    }
                }
            } else {
                filterField
                Rule()
                content(now: .now)
            }
        }
        .frame(width: width)
        .frame(maxHeight: .infinity, alignment: .top)
        .overlay(alignment: .trailing) { Rectangle().fill(Color.hairline).frame(width: 1) }
        // The keyboard goes where the model says, and the model learns when
        // a click moved it.
        .onChange(of: model.isFiltering) { _, wanted in isFiltering = wanted }
        .onChange(of: isFiltering) { _, has in model.isFiltering = has }
    }

    private var header: some View {
        HStack(spacing: 10) {
            title.font(Theme.sans(15, weight: .semibold)).foregroundStyle(Color.ink).lineLimit(1).layoutPriority(1)
            // Next to a long name, the number alone rather than a cut word.
            ViewThatFits(in: .horizontal) {
                SystemLabel(count).fixedSize()
                SystemLabel(verbatim: "\(model.entryRows.count)").fixedSize()
            }
            Spacer(minLength: 4)
            Button {
                model.newEntry()
            } label: {
                HStack(spacing: 6) {
                    Icon(.Icons.plus)
                    KeyCap(key: "⌘N")
                }
                .foregroundStyle(Color.ink)
                .padding(.horizontal, 6)
                .padding(.vertical, 4)
                .border(Color.ink, width: 1)
                .contentShape(Rectangle())
            }
            .buttonStyle(PressedStyle())
            .accessibilityLabel(Text(.menuNew))
        }
        .padding(.leading, 16)
        .padding(.trailing, 12)
        .frame(height: 48)
    }

    private var title: Text {
        switch model.section {
        case .all, .sync, .health: Text(.sidebarAll)
        case .found(let found): Text(verbatim: found.title)
        case .otp: Text(.sidebarOtp)
        case .dev: Text(.sidebarDev)
        case .recents: Text(.sidebarRecents)
        case .folder(let folder): Text(verbatim: FolderTree.name(of: folder))
        }
    }

    private var count: LocalizedStringResource {
        let count = model.entryRows.count
        return switch model.section {
        case .otp: .listAccounts(count: count)
        case .dev: .listSecrets(count: count)
        default: .listCount(count: count)
        }
    }

    private var filterField: some View {
        HStack(spacing: 8) {
            Icon(.Icons.search).foregroundStyle(Color.secondaryInk)
            TextField(text: $model.filter, prompt: Text(.listFilter).foregroundStyle(Color.secondaryInk)) {
                Text(.listFilter)
            }
            .textFieldStyle(.plain)
            .font(Theme.sans(13))
            .foregroundStyle(Color.ink)
            .tint(Color.ink)
            .autocorrectionDisabled()
            .focused($isFiltering)
            .disabled(model.sheet != nil)
            KeyCap(key: isFiltering ? "ESC" : "⌘F", color: .secondaryInk)
        }
        .padding(.leading, 16)
        .padding(.trailing, 12)
        .frame(height: 36)
        .background(isFiltering ? Color.paper : Color.surface)
    }

    @ViewBuilder
    private func content(now: Date) -> some View {
        if let failure = model.vault.failure {
            note(Failure(failure).label, Failure(failure).title)
        } else if !model.vault.isLoaded {
            Spacer()
        } else if model.rows.isEmpty {
            empty
        } else {
            list(now: now)
        }
    }

    @ViewBuilder
    private var empty: some View {
        if !model.filter.isEmpty {
            note(.emptyNoMatchLabel, .emptyNoMatchTitle(query: model.filter))
        } else if model.section == .otp {
            if let failure = model.codesFailure {
                note(failure.label, failure.title)
            } else if model.isLoadingCodes {
                note(.detailOtp, .listCodesLoading)
            } else {
                note(.detailOtp, .listNoCodesTitle)
            }
        } else if model.section == .dev {
            note(.sidebarDev, .listNoDevTitle)
        } else if model.section == .recents {
            note(.menuRecents, .listNoRecentsTitle)
        } else if case .found = model.section {
            note(.healthKicker, .healthFoundEmptyTitle)
        } else {
            note(.emptyStoreLabel, .emptyStoreTitle)
        }
    }

    /// A short word in place of the list: the detail column says the rest.
    private func note(_ label: LocalizedStringResource, _ title: LocalizedStringResource) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            SystemLabel(label)
            Text(title).font(Theme.sans(13)).foregroundStyle(Color.ink).fixedSize(horizontal: false, vertical: true)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .padding(.leading, 16)
        .padding(.trailing, 12)
        .padding(.top, 14)
    }

    private func list(now: Date) -> some View {
        ScrollViewReader { scroll in
            ScrollView {
                LazyVStack(spacing: 0) {
                    Color.clear.frame(height: 0).id(Self.top)
                    ForEach(model.rows) { row in
                        switch row {
                        case .favorites(let count):
                            band(SystemLabel(.favoritesTitle), count: count) { FavoriteStar(size: 10).frame(width: 11) }
                        case .group(let folder, let count):
                            band(SystemLabel(verbatim: folder), count: count) { Icon(.Icons.folder, size: 11) }
                        case .entry(let entry):
                            ManagerEntryRow(
                                entry: entry, subtitle: subtitle(entry), isSelected: entry.path == model.selection,
                                code: model.section == .otp ? model.code(for: entry.path, at: now) : nil,
                                showsCode: model.section == .otp,
                                // Where both kinds meet, each line says which it is.
                                showsKind: model.section != .otp && model.section != .dev,
                                // The band of the favorites already says it.
                                showsStar: entry.isFavorite && !isInBand(entry),
                                toggleFavorite: { model.toggleFavorite(entry) }
                            )
                            .id(entry.path)
                            .contentShape(Rectangle())
                            .onTapGesture { model.select(entry.path) }
                        }
                        Rule()
                    }
                }
            }
            .scrollIndicators(.never)
            // Another list starts at its top: a folder selects no entry.
            .onChange(of: model.section) { scroll.scrollTo(Self.top) }
            .onChange(of: model.selection) { showSelection(scroll) }
            // Pinned, or no longer: its line went elsewhere.
            .onChange(of: model.selectedEntry?.isFavorite) { showSelection(scroll) }
        }
    }

    private func showSelection(_ scroll: ScrollViewProxy) {
        guard let selection = model.selection else { return }
        // The first entry comes back with the title of its folder above it.
        if selection == firstPath { scroll.scrollTo(Self.top) } else { scroll.scrollTo(selection) }
    }

    /// A grey band: a title is not an entry.
    private func band(_ title: SystemLabel, count: Int, @ViewBuilder icon: () -> some View) -> some View {
        HStack(spacing: 6) {
            icon().foregroundStyle(Color.secondaryInk)
            title
            SystemLabel(verbatim: "· \(count)", color: .tertiaryInk)
            Spacer()
        }
        .padding(.leading, 16)
        .padding(.top, 10)
        .padding(.bottom, 6)
        .background(Color.surface)
    }

    /// True for a favorite of the whole store: it left its folder for the top.
    private func isInBand(_ entry: Entry) -> Bool {
        model.section == .all && model.filter.isEmpty && entry.isFavorite
    }

    /// Marks the very top of the list, above the first folder title.
    private static let top = "list.top"

    private var firstPath: String? {
        for case .entry(let entry) in model.rows { return entry.path }
        return nil
    }

    /// The second line of an entry: its username once the entry was
    /// decrypted in this session; before that, only what the store says
    /// without a key.
    private func subtitle(_ entry: Entry) -> String {
        let text: String =
            if let env = entry.env, model.section == .dev || model.facts[entry.path]?.username == nil {
                // A secret for developers is known by its variable.
                env
            } else if let facts = model.facts[entry.path] {
                facts.username ?? String(localized: .listNoUsername)
            } else if let lastUsed = entry.lastUsed {
                String(localized: .listUsed(when: EntryRow.ago(lastUsed)))
            } else {
                // Opened to be read, never copied from.
                String(localized: entry.hasOtp == nil ? .listNeverOpened : .listNeverUsed)
            }
        return (model.rowsShowFolder || isInBand(entry)) && !entry.folder.isEmpty ? entry.folder + " · " + text : text
    }
}

/// One line of the list: the name, a second line, and at the end the
/// two-factor tag or the code itself.
private struct ManagerEntryRow: View {
    let entry: Entry
    let subtitle: String
    let isSelected: Bool
    let code: OtpCode?
    let showsCode: Bool
    let showsKind: Bool
    let showsStar: Bool
    let toggleFavorite: () -> Void
    @State private var isHovered = false

    var body: some View {
        HStack(spacing: 8) {
            if showsKind { kind }
            VStack(alignment: .leading, spacing: 1) {
                Text(verbatim: entry.name)
                    .font(Theme.sans(14, weight: .medium))
                    .foregroundStyle(isSelected ? Color.onHighlight : Color.ink)
                    .frame(height: 20)
                Text(verbatim: subtitle)
                    .font(Theme.sans(12))
                    .foregroundStyle(isSelected ? Color.onHighlight : Color.secondaryInk)
                    .frame(height: 16)
            }
            .lineLimit(1)
            Spacer(minLength: 8)
            if showsCode {
                Text(verbatim: code.map { Formats.code($0.code) } ?? "··· ···")
                    .font(Theme.mono(15))
                    .monospacedDigit()
                    .foregroundStyle(isSelected ? Color.onHighlight : code == nil ? Color.tertiaryInk : Color.ink)
            } else {
                if let expiry = entry.expiry, let tag = expiry.tag {
                    Tag(text: tag, color: isSelected ? .onHighlight : expiry.isOverdue ? .danger : .warning)
                }
                if entry.hasOtp == true {
                    Tag(text: .tagOtp, color: isSelected ? .onHighlight : nil)
                }
            }
            if showsStar { FavoriteStar().foregroundStyle(isSelected ? Color.onHighlight : Color.secondaryInk) }
        }
        .padding(.leading, 16)
        .padding(.trailing, 12)
        .padding(.vertical, 8)
        .background(isSelected ? Color.highlight : Color.clear)
        .onHover { isHovered = $0 }
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(isSelected ? .isSelected : [])
    }

    /// An account, or a secret for developers: the icons of the sidebar.
    /// Under the pointer, the star that pins the entry.
    private var kind: some View {
        Group {
            if isHovered {
                Button(action: toggleFavorite) {
                    FavoriteStar(isOn: entry.isFavorite, size: 13)
                        .frame(width: 16, height: 36)
                        .contentShape(Rectangle())
                }
                .buttonStyle(PressedStyle())
                .help(Text(entry.isFavorite ? .favoritesRemove : .favoritesAdd))
            } else {
                Icon(entry.isDevSecret ? .Icons.terminal : .Icons.user, size: 13)
                    .accessibilityLabel(Text(entry.isDevSecret ? .newKindDev : .newKindAccount))
            }
        }
        .foregroundStyle(isSelected ? Color.onHighlight : Color.secondaryInk)
        .frame(width: 16)
    }
}

/// "All codes change in 18 s", with its bar: the header of the
/// two-factor view.
private struct CodesClock: View {
    let now: Date

    var body: some View {
        let remaining = 30 - Int(now.timeIntervalSince1970) % 30
        VStack(alignment: .leading, spacing: 6) {
            SystemLabel(.listCodesChange(seconds: remaining), color: .ink).frame(height: 20)
            ProgressBar(fraction: Double(remaining) / 30, height: 3)
        }
        .padding(.leading, 16)
        .padding(.trailing, 12)
        .padding(.vertical, 5)
        .background(Color.surface)
    }
}

extension EnvironmentValues {
    /// The width of the list between the sidebar and the detail.
    @Entry var listWidth: CGFloat = 320
}
