import ChjaveCore
import ChjaveKit
import SwiftUI

/// The sync view: where the store stands against its remote, then the
/// journal of what was sent and received. It takes the place of the list
/// and the detail.
struct SyncView: View {
    let model: ManagerModel

    private var vault: VaultModel { model.vault }
    private var journal: JournalModel { model.journal }
    private var status: SyncStatus? { vault.syncStatus }

    var body: some View {
        VStack(spacing: 0) {
            DetailHead(kicker: Text(.errorLabelSync), title: String(localized: title), detail: detail) {
                if vault.syncBadge != .localOnly {
                    ActionButton(title: buttonTitle, kind: vault.syncBadge == .conflict ? .primary : .secondary, size: .small, key: "⌘S") {
                        model.synchronize()
                    }
                    .disabled(vault.syncBadge == .syncing)
                }
            }
            if vault.sharedSpaces.isEmpty {
                if let status, status.isRepository {
                    strip(status)
                    Rule()
                }
            } else {
                ForEach(vault.spaces, id: \.folder) { space in
                    spaceStrip(space)
                    Rule()
                }
            }
            if let failure {
                Banner(failure).padding(.horizontal, 24).padding(.top, 16)
            }
            lines
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        // A sync, a change: the journal is read again.
        .onChange(of: vault.syncStatus) { Task { await journal.refresh() } }
    }

    /// What stops the sync, or why something did not come back.
    private var failure: Failure? {
        switch vault.syncActivity {
        case .failed(let error): Failure(error)
        case .conflict: journal.restoring.failure ?? Failure(VaultError.Conflict)
        case .idle, .syncing, .offline: journal.restoring.failure
        }
    }

    // MARK: The head

    private var buttonTitle: LocalizedStringResource {
        if vault.syncBadge == .conflict { return .syncViewSettle }
        return isOffline ? .syncViewRetry : .menuSync
    }

    private var isOffline: Bool {
        if case .offline = vault.syncBadge { true } else { false }
    }

    /// Git notes when it last tried to reach the remote, even when nothing
    /// answered: offline, that time is the last attempt, not the last contact.
    private var lastAttempt: Date? {
        status?.lastSync.map(Date.init(unixSeconds:))
    }

    private var title: LocalizedStringResource {
        switch vault.syncBadge {
        case .upToDate: return .syncViewUpToDateTitle
        case .toSend(let count): return .syncViewToSendTitle(count: count)
        case .syncing: return .syncViewSyncingTitle
        case .offline: return .syncViewOfflineTitle
        case .conflict: return .errorConflictTitle
        case .failed: return .errorGitTitle
        case .localOnly: return status?.isRepository == true ? .errorNoRemoteTitle : .journalNoGitTitle
        }
    }

    private var detail: LocalizedStringResource {
        switch vault.syncBadge {
        case .upToDate:
            status?.lastSync.map { .syncViewUpToDateDetail(when: Formats.ago($0)) } ?? .syncViewUpToDateDetailNever
        case .toSend: .syncViewToSendDetail
        case .syncing: .syncViewSyncingDetail
        case .offline: .syncViewOfflineDetail
        case .conflict, .failed: .syncViewBlockedDetail
        case .localOnly: status?.isRepository == true ? .errorNoRemoteDetail : .journalNoGitDetail
        }
    }

    // MARK: The facts

    private func strip(_ status: SyncStatus) -> some View {
        HStack(alignment: .top, spacing: 24) {
            cell(.syncViewRemote, width: 300) {
                Text(verbatim: status.remoteUrl.map(Formats.remote) ?? String(localized: .syncViewNone))
                    .font(Theme.mono(12, weight: .regular))
                    .lineLimit(1)
                    .truncationMode(.middle)
            }
            cell(.syncViewBranch, width: 120) {
                Text(verbatim: status.branch ?? String(localized: .syncViewNone))
                    .font(Theme.mono(12, weight: .regular))
                    .lineLimit(1)
            }
            cell(.syncViewToSend) {
                Text(status.ahead > 0 ? .syncViewChanges(count: Int(status.ahead)) : .syncViewNothing)
            }
            if isOffline {
                cell(.syncViewLastAttempt) {
                    Text(verbatim: lastAttempt.map(Formats.moment) ?? String(localized: .syncViewNone))
                }
            } else {
                cell(.syncViewToReceive) {
                    Text(status.behind > 0 ? .syncViewChanges(count: Int(status.behind)) : .syncViewNothing)
                }
            }
        }
        .padding(.leading, 28)
        .padding(.trailing, 24)
        .padding(.top, 12)
        .padding(.bottom, 14)
        .background(Color.surface)
    }

    /// With several spaces, one line each: which one, where it stands, where
    /// it lives, what it has to send.
    private func spaceStrip(_ space: Space) -> some View {
        let badge = vault.badge(of: space.folder)
        let summary = SyncSummary(badge: badge, lastSync: space.status.lastSync)
        return HStack(spacing: 12) {
            SyncDot(badge: badge)
            Text(verbatim: ManagerModel.title(of: space.folder))
                .font(Theme.sans(13.5, weight: .semibold))
                .lineLimit(1)
                .frame(width: 150, alignment: .leading)
            HStack(spacing: 6) {
                Text(summary.title).font(Theme.sans(13))
                if let detail = summary.detail {
                    Text(detail).font(Theme.sans(13)).foregroundStyle(Color.secondaryInk)
                }
            }
            .lineLimit(1)
            Spacer(minLength: 12)
            Text(verbatim: space.status.remoteUrl.map(Formats.remote) ?? "")
                .font(Theme.mono(12, weight: .regular))
                .foregroundStyle(Color.secondaryInk)
                .lineLimit(1)
                .truncationMode(.middle)
        }
        .foregroundStyle(Color.ink)
        .padding(.leading, 28)
        .padding(.trailing, 24)
        .frame(height: 38)
        .background(Color.surface)
        .contentShape(Rectangle())
        .onTapGesture { model.section = .folder(space.folder) }
    }

    private func cell(
        _ label: LocalizedStringResource, width: CGFloat? = nil, @ViewBuilder value: () -> some View
    ) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            SystemLabel(label)
            value()
                .font(Theme.sans(13))
                .foregroundStyle(Color.ink)
                .frame(height: 18)
        }
        .frame(width: width, alignment: .leading)
        .frame(maxWidth: width == nil ? .infinity : nil, alignment: .leading)
    }

    // MARK: The journal

    @ViewBuilder
    private var lines: some View {
        let lines = journal.journal
        if lines.lines.isEmpty {
            if status?.isRepository == true {
                Message(label: .journalEmptyLabel, title: .journalEmptyTitle, detail: .journalEmptyDetail)
            }
            Spacer(minLength: 0)
        } else {
            ScrollViewReader { proxy in
                ScrollView {
                    LazyVStack(spacing: 0) {
                        if !lines.pending.isEmpty {
                            GroupTitle(text: String(localized: .syncViewPending(count: lines.pending.count)))
                            ForEach(lines.pending, id: \.rowId) { line in row(line) }
                        }
                        ForEach(lines.days) { day in
                            GroupTitle(text: Formats.journalDay(day.date))
                            ForEach(day.lines, id: \.rowId) { line in row(line) }
                        }
                    }
                }
                .scrollIndicators(.never)
                .onChange(of: journal.selection) {
                    if let line = journal.selectedLine { proxy.scrollTo(line.rowId) }
                }
            }
        }
    }

    private func row(_ line: Journal.Line) -> some View {
        JournalRow(line: line, isSelected: line.id == journal.selection)
            .id(line.rowId)
            .contentShape(Rectangle())
            .onTapGesture { journal.select(line.id) }
    }
}

/// The title of a group of lines: "today · Friday 4 December".
private struct GroupTitle: View {
    let text: String

    var body: some View {
        VStack(spacing: 0) {
            SystemLabel(verbatim: text, color: .ink)
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.leading, 28)
                .padding(.trailing, 24)
                .padding(.top, 14)
                .padding(.bottom, 7)
            Rule()
        }
    }
}

/// One change, as a sentence: when, which way it went, who, what.
private struct JournalRow: View {
    let line: Journal.Line
    let isSelected: Bool

    var body: some View {
        let ink = isSelected ? Color.onHighlight : Color.ink
        let quiet = isSelected ? Color.onHighlight : Color.secondaryInk
        VStack(spacing: 0) {
            HStack(spacing: 12) {
                Text(verbatim: Formats.time(line.date))
                    .font(Theme.mono(12, weight: .regular))
                    .foregroundStyle(quiet)
                    .frame(width: 44, alignment: .leading)
                sign(ink).frame(width: 104, alignment: .leading)
                Avatar(name: line.commit.author, solid: line.isMine, onSelection: isSelected)
                Text(line.sentence)
                    .font(Theme.sans(13.5))
                    .foregroundStyle(ink)
                    .lineLimit(1)
                    .truncationMode(.middle)
                    .frame(maxWidth: .infinity, alignment: .leading)
                if !line.isPending {
                    Text(verbatim: String(line.commit.id.prefix(7)))
                        .font(Theme.mono(11, weight: .regular))
                        .foregroundStyle(quiet)
                }
            }
            .padding(.leading, 28)
            .padding(.trailing, 24)
            .padding(.vertical, 9)
            .background(isSelected ? Color.highlight : Color.clear)
            Rule()
        }
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(isSelected ? .isSelected : [])
    }

    @ViewBuilder
    private func sign(_ color: Color) -> some View {
        if line.isPending {
            HStack(spacing: 8) {
                Rectangle().fill(Color.clear).frame(width: 8, height: 8).border(color, width: 1)
                SystemLabel(.journalPending, color: color)
            }
        } else if line.staysHere {
            SystemLabel(.journalLocal, color: color)
        } else {
            HStack(spacing: 6) {
                Icon(line.isMine ? .Icons.exportFile : .Icons.importFile, size: 14).foregroundStyle(color)
                SystemLabel(line.isMine ? .journalSent : .journalReceived, color: color)
            }
        }
    }
}
