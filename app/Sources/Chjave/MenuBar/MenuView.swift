import ChjaveCore
import Observation
import SwiftUI

/// What each line of the menu does. Given by the app delegate.
struct MenuActions {
    var search: () -> Void = {}
    var newEntry: () -> Void = {}
    var openApp: () -> Void = {}
    var copyPassword: (Entry) -> Void = { _ in }
    var openEntry: (Entry) -> Void = { _ in }
    var sync: () -> Void = {}
    var lock: () -> Void = {}
    var settings: () -> Void = {}
    var quit: () -> Void = {}
}

/// The selected line of the menu, and how lines run their action.
@MainActor
@Observable
final class MenuModel {
    var selection = 0
    /// How many favorites the screen has room for: see `QuickEntries`.
    var favoriteLimit = 5
    @ObservationIgnored var actions = MenuActions()
    @ObservationIgnored var close: () -> Void = {}

    /// Lines that are always there: search, new, open, sync, lock,
    /// settings, quit.
    static let fixedRows = 7

    func move(by offset: Int, among count: Int) {
        selection = min(max(selection + offset, 0), count - 1)
    }

    /// Closes the menu, then runs `action`.
    func run(_ action: () -> Void) {
        close()
        action()
    }

    /// Runs the selected line. Lines are numbered from the top: three fixed
    /// ones, the entries, then four fixed ones.
    func runSelected(entries: [Entry]) {
        let afterEntries = selection - 3 - entries.count
        switch selection {
        case 0: run(actions.search)
        case 1: run(actions.newEntry)
        case 2: run(actions.openApp)
        case 3..<(3 + entries.count): run { actions.copyPassword(entries[selection - 3]) }
        default:
            switch afterEntries {
            case 0: run(actions.sync)
            case 1: run(actions.lock)
            case 2: run(actions.settings)
            default: run(actions.quit)
            }
        }
    }

    /// Runs the line that carries `⌘` plus `character`. False if none does.
    func runShortcut(_ character: String, entries: [Entry]) -> Bool {
        switch character {
        case "n": run(actions.newEntry)
        case "o": run(actions.openApp)
        case "l": run(actions.lock)
        case ",": run(actions.settings)
        case "q": run(actions.quit)
        default:
            guard let index = Int(character), entries.indices.contains(index - 1) else { return false }
            run { actions.copyPassword(entries[index - 1]) }
        }
        return true
    }
}

/// The menu under the menu bar icon: the sync state, the three main
/// actions, the favorites and the last entries used, each one click away.
struct MenuView: View {
    let model: MenuModel
    let vault: VaultModel
    let lock: LockModel
    let hotKey: HotKeyModel
    let updates: UpdateModel
    let expiry: ExpiryModel

    static let recentCount = 3
    static let width: CGFloat = 320

    var body: some View {
        let quick = QuickEntries(vault: vault, favoriteLimit: model.favoriteLimit)
        VStack(spacing: 0) {
            HStack(spacing: 8) {
                Mark()
                Text(verbatim: "Chjave").font(Theme.sans(13, weight: .semibold)).foregroundStyle(Color.ink)
                Spacer()
                SyncIndicator(badge: vault.syncBadge, isLocked: lock.isLocked)
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 10)
            .background(Color.surface)
            Rule(strong: true)
            if let update = updateLine {
                NoteStrip(text: update.text, action: update.action) {
                    model.run(updates.act)
                }
                Rule()
            }
            // What to renew, and the first of them: the others follow it in the window.
            if let summary = expiry.summary, let first = expiry.due.first, let when = first.expiry {
                NoteStrip(
                    text: Text(summary), detail: Text(verbatim: first.name + " · ") + Text(when.words), icon: .Icons.clock,
                    edge: when.daysLeft < 0 ? .danger : .warning, action: .menuExpiryShow
                ) {
                    model.run { model.actions.openEntry(first) }
                }
                Rule()
            }

            // The global shortcut, as chosen in the settings. Not printed when macOS did not grant it.
            row(0, .menuSearch, key: hotKey.isFree ? hotKey.current.label : "", icon: .Icons.search) {
                model.run(model.actions.search)
            }
            row(1, .menuNew, key: "⌘N", icon: .Icons.plus) { model.run(model.actions.newEntry) }
            row(2, .menuOpen, key: "⌘O", icon: .Icons.ext) { model.run(model.actions.openApp) }

            entries(.favoritesTitle, quick.favorites, from: 0)
            entries(.menuRecents, quick.recents, from: quick.favorites.count)

            Rule()
            let base = 3 + quick.all.count
            row(base, .menuSync, subtitle: lastSync, key: "⌘S", icon: .Icons.sync) { model.run(model.actions.sync) }
            row(base + 1, .menuLock, key: "⌘L", icon: .Icons.lock) { model.run(model.actions.lock) }
            Rule()
            row(base + 2, .menuSettings, key: "⌘,", icon: .Icons.sliders) { model.run(model.actions.settings) }
            row(base + 3, .menuQuit, key: "⌘Q", icon: nil) { model.run(model.actions.quit) }
        }
        .frame(width: Self.width)
        .background(Color.paper)
        .border(Color.ink, width: 1)
    }

    /// The favorites, or the recent ones: a title, then a line for each.
    /// `first` is how many entries stand above.
    @ViewBuilder
    private func entries(_ title: LocalizedStringResource, _ entries: [Entry], from first: Int) -> some View {
        if !entries.isEmpty {
            Rule()
            HStack {
                SystemLabel(title)
                Spacer()
            }
            .padding(.horizontal, 14)
            .padding(.top, 8)
            .padding(.bottom, 2)
            ForEach(Array(entries.enumerated()), id: \.element.path) { offset, entry in
                let index = first + offset
                MenuRow(
                    title: Text(verbatim: entry.name), subtitle: entry.folder.isEmpty ? nil : Text(verbatim: entry.folder),
                    key: "⌘\(index + 1)", icon: nil, isSelected: model.selection == 3 + index
                ) { model.run { model.actions.copyPassword(entry) } }
                .onHover { if $0 { model.selection = 3 + index } }
            }
        }
    }

    private func row(
        _ index: Int, _ title: LocalizedStringResource, subtitle: Text? = nil, key: String, icon: ImageResource?,
        action: @escaping () -> Void
    ) -> some View {
        MenuRow(title: Text(title), subtitle: subtitle, key: key, icon: icon, isSelected: model.selection == index, action: action)
            .onHover { if $0 { model.selection = index } }
    }

    /// A new version found or ready: above everything, until it is installed.
    private var updateLine: (text: Text, action: LocalizedStringResource)? {
        switch updates.state {
        case .idle: nil
        case .available(let version): (Text(.menuUpdateAvailable(version: version)), .menuUpdateShow)
        case .ready(let version): (Text(.menuUpdateReady(version: version)), .menuUpdateRestart)
        }
    }

    /// "up to date 2 min ago", once a sync has happened.
    private var lastSync: Text? {
        guard let lastSync = vault.syncStatus?.lastSync, vault.syncStatus?.upstream != nil else { return nil }
        return Text(.menuSyncLast(when: EntryRow.ago(lastSync)))
    }
}

/// "Version 0.2.0 ready · Restart", "2 keys expire soon · Show": a note with
/// a thick edge, as a banner is drawn. Not a line of the menu: the accent
/// there means "selected", and the keyboard's path through the menu stays
/// the same every day.
private struct NoteStrip: View {
    let text: Text
    var detail: Text?
    var icon: ImageResource = .Icons.importFile
    var edge: Color = .highlight
    let action: LocalizedStringResource
    let run: () -> Void
    @State private var isHovered = false

    var body: some View {
        Button(action: run) {
            HStack(spacing: 10) {
                Icon(icon)
                VStack(alignment: .leading, spacing: 2) {
                    text.font(Theme.sans(13, weight: .medium))
                    if let detail {
                        detail.font(Theme.sans(12)).foregroundStyle(Color.secondaryInk).lineLimit(1).truncationMode(.middle)
                    }
                }
                Spacer()
                Text(action)
                    .font(Theme.mono(10.5, weight: .medium))
                    .textCase(.uppercase)
                    .kerning(0.84)
                    .padding(.horizontal, 6)
                    .padding(.vertical, 3)
                    .foregroundStyle(isHovered ? Color.onHighlight : Color.ink)
                    .background(isHovered ? Color.highlight : Color.clear)
                    .border(Color.ink, width: 1)
            }
            .foregroundStyle(Color.ink)
            .padding(.leading, 14)
            .padding(.trailing, 14)
            .padding(.vertical, 9)
            .background(Color.surface)
            .overlay(alignment: .leading) { Rectangle().fill(edge).frame(width: 4) }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .onHover { isHovered = $0 }
    }
}

/// One line of the menu: an icon, a title, an optional second line, a key.
private struct MenuRow: View {
    let title: Text
    let subtitle: Text?
    let key: String
    let icon: ImageResource?
    let isSelected: Bool
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            HStack(spacing: 10) {
                if let icon {
                    Icon(icon)
                }
                VStack(alignment: .leading, spacing: 1) {
                    title.font(Theme.sans(13, weight: .medium))
                    if let subtitle {
                        subtitle
                            .font(Theme.mono(10.5))
                            .textCase(.uppercase)
                            .kerning(0.84)
                            .foregroundStyle(isSelected ? Color.onHighlight : Color.secondaryInk)
                    }
                }
                Spacer()
                SystemLabel(verbatim: key, color: isSelected ? .onHighlight : .secondaryInk)
            }
            .foregroundStyle(isSelected ? Color.onHighlight : Color.ink)
            .padding(.horizontal, 14)
            .padding(.vertical, 8)
            .background(isSelected ? Color.highlight : Color.clear)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }
}
