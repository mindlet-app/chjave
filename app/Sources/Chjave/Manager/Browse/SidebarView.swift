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

                    let blocks = model.spaceBlocks
                    if blocks.count > 1 {
                        ForEach(blocks) { block in
                            SpaceTitle(
                                name: ManagerModel.title(of: block.folder),
                                badge: model.vault.badge(of: block.folder),
                                people: block.folder.isEmpty ? nil : model.vault.keyCount(of: block.folder),
                                waiting: model.vault.waitingKeys(in: block.folder),
                                isOn: model.section == .folder(block.folder)
                            ) { model.section = .folder(block.folder) }
                            ForEach(block.lines) { folder in folderRow(folder) }
                        }
                    } else if let folders = blocks.first?.lines, !folders.isEmpty {
                        SystemLabel(.sidebarFolders)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            .padding(.leading, 16)
                            .padding(.top, 18)
                            .padding(.bottom, 6)
                        ForEach(folders) { folder in folderRow(folder) }
                    }
                    addSpaceRow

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

    /// The way to the spaces, always at the end of the folders.
    private var addSpaceRow: some View {
        Button {
            model.openAddSpace(.join)
        } label: {
            HStack(spacing: 10) {
                Icon(.Icons.plus)
                Text(.sidebarAddSpace).font(Theme.sans(13)).lineLimit(1)
                Spacer(minLength: 0)
            }
            .foregroundStyle(Color.secondaryInk)
            .padding(.leading, 16)
            .padding(.trailing, 12)
            .frame(height: 30)
            .contentShape(Rectangle())
        }
        .buttonStyle(PressedStyle())
        .padding(.top, 4)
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

/// The title of a block: a space, where it stands, and how many people read
/// it. A click shows all it holds.
private struct SpaceTitle: View {
    let name: String
    let badge: SyncBadge
    let people: Int?
    /// Keys that wait for you to check them.
    let waiting: Int
    let isOn: Bool
    let open: () -> Void

    var body: some View {
        Button(action: open) {
            HStack(spacing: 8) {
                SyncDot(badge: badge)
                SystemLabel(verbatim: name, color: .ink).truncationMode(.middle)
                Spacer(minLength: 2)
                if waiting > 0 {
                    ReminderBadge(reminder: Reminder(icon: .Icons.key, count: waiting, label: .sidebarKeysWaiting(count: waiting)))
                } else if let people {
                    HStack(spacing: 2) {
                        Icon(.Icons.user, size: 12)
                        Text(verbatim: "\(people)").font(Theme.mono(11))
                    }
                    .foregroundStyle(Color.secondaryInk)
                    .help(Text(.sidebarSharedWith(count: people)))
                }
            }
            .padding(.leading, 16)
            .padding(.trailing, 12)
            .frame(height: 28)
            .background(isOn ? Color.paper : Color.clear)
            .overlay(alignment: .leading) { Rectangle().fill(isOn ? Color.ink : Color.clear).frame(width: 3) }
            .contentShape(Rectangle())
        }
        .buttonStyle(PressedStyle())
        .padding(.top, 14)
        .padding(.bottom, 2)
        .help(Text(SyncSummary(badge: badge, lastSync: nil).title))
        .accessibilityAddTraits(isOn ? .isSelected : [])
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
