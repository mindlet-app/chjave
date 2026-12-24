import SwiftUI

/// The left column: the views of the store, its folders, and at the bottom
/// the sync state, always in sight.
struct SidebarView: View {
    let model: ManagerModel

    static let width: CGFloat = 228

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 8) {
                Mark()
                Text(.sidebarVault).font(Theme.sans(13, weight: .semibold)).foregroundStyle(Color.ink)
                Spacer(minLength: 4)
                RowAction(label: .sidebarLock, key: "⌘L") { model.lock() }
            }
            .padding(.leading, 16)
            .padding(.trailing, 12)
            .frame(height: 48)
            Rule()

            ScrollView {
                VStack(spacing: 0) {
                    row(.all, icon: .Icons.key, title: Text(.sidebarAll), key: "⌘1")
                    devRow
                    row(.otp, icon: .Icons.clock, title: Text(.sidebarOtp), key: "⌘3")
                    row(.recents, icon: .Icons.history, title: Text(.sidebarRecents), key: "⌘4")

                    let folders = model.folderLines
                    if !folders.isEmpty {
                        SystemLabel(.sidebarFolders)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .padding(.leading, 16)
                            .padding(.top, 18)
                            .padding(.bottom, 6)
                        ForEach(folders) { folder in folderRow(folder) }
                    }

                    SystemLabel(.sidebarCare)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .padding(.leading, 16)
                        .padding(.top, 18)
                        .padding(.bottom, 6)
                    healthRow
                }
                .padding(.top, 8)
            }
            .scrollIndicators(.never)

            Rule()
            SyncFoot(vault: model.vault, isOn: model.section == .sync) { model.section = .sync }
        }
        .frame(width: Self.width)
        .background(Color.surface)
        .overlay(alignment: .trailing) { Rectangle().fill(Color.hairline).frame(width: 1) }
    }

    /// The secrets for developers. Those to renew are a reminder beside the
    /// shortcut, in sight whatever the section.
    private var devRow: some View {
        let due = model.dueCount
        return SidebarRow(
            icon: .Icons.terminal, title: Text(.sidebarDev), key: "⌘2",
            reminder: due > 0 ? Reminder(icon: .Icons.clock, count: due, label: .sidebarDevDue(count: due)) : nil,
            isOn: model.section == .dev
        ) {
            model.section = .dev
        }
    }

    /// The points of the health still open, a reminder like the secrets to
    /// renew.
    private var healthRow: some View {
        let open = model.health.openCount
        let isOn: Bool
        switch model.section {
        case .health, .found: isOn = true
        default: isOn = false
        }
        return SidebarRow(
            icon: .Icons.shield, title: Text(.sidebarHealth), key: "⌘5",
            reminder: open > 0 ? Reminder(icon: .Icons.warn, count: open, label: .sidebarHealthOpen(count: open)) : nil,
            isOn: isOn
        ) {
            model.section = .health
        }
    }

    /// A folder of the tree. A click shows it; a click on its arrow, or a
    /// second one on its name, folds or unfolds it.
    private func folderRow(_ folder: FolderNode) -> some View {
        let people = model.vault.keyCount(of: folder.path)
        // Said once, on the folder that is shared, not on each one inside.
        let isSharedHere = people > 1 && model.vault.listFolder(of: folder.path) == folder.path
        let isOn = model.section == .folder(folder.path)
        let isOpen = model.openFolders.contains(folder.path)
        return SidebarRow(
            icon: .Icons.folder, title: Text(verbatim: folder.name), count: folder.count,
            people: isSharedHere ? people : nil, depth: folder.depth, isOn: isOn
        ) {
            if isOn, folder.hasChildren {
                model.setFolder(folder.path, open: !isOpen)
            } else {
                model.section = .folder(folder.path)
            }
        }
        .overlay(alignment: .leading) {
            if folder.hasChildren {
                Button {
                    model.setFolder(folder.path, open: !isOpen)
                } label: {
                    Icon(isOpen ? .Icons.down : .Icons.right, size: 10)
                        .foregroundStyle(Color.secondaryInk)
                        .frame(width: 16, height: 30)
                        .contentShape(Rectangle())
                }
                .buttonStyle(PressedStyle())
                .padding(.leading, 2 + SidebarRow.indent * CGFloat(folder.depth))
                .accessibilityLabel(Text(isOpen ? .sidebarFold(folder: folder.name) : .sidebarUnfold(folder: folder.name)))
            }
        }
        .help(folder.path)
    }

    private func row(
        _ section: ManagerModel.Section, icon: ImageResource, title: Text, key: String? = nil, count: Int? = nil
    ) -> some View {
        SidebarRow(icon: icon, title: title, key: key, count: count, isOn: model.section == section) {
            model.section = section
        }
    }
}

/// The foot of the sidebar: the sync state in two words, and the way to
/// its journal.
private struct SyncFoot: View {
    let vault: VaultModel
    let isOn: Bool
    let open: () -> Void

    var body: some View {
        Button(action: open) {
            let summary = SyncSummary(badge: vault.syncBadge, lastSync: vault.syncStatus?.lastSync)
            HStack(spacing: 10) {
                SyncDot(badge: vault.syncBadge)
                VStack(alignment: .leading, spacing: 1) {
                    SystemLabel(summary.title, color: .ink)
                    if let detail = summary.detail {
                        Text(detail).font(Theme.sans(12)).foregroundStyle(Color.secondaryInk).lineLimit(1)
                    }
                }
                Spacer(minLength: 4)
                KeyCap(key: "⌘J", color: .secondaryInk)
            }
            .padding(.leading, 16)
            .padding(.trailing, 12)
            .padding(.top, 10)
            .padding(.bottom, 12)
            .background(isOn ? Color.paper : Color.clear)
            .overlay(alignment: .leading) { Rectangle().fill(isOn ? Color.ink : Color.clear).frame(width: 3) }
            .contentShape(Rectangle())
        }
        .buttonStyle(PressedStyle())
        .accessibilityLabel(Text(.sidebarSyncOpen))
    }
}
