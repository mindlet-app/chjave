import ChjaveCore
import ChjaveNotices
import SwiftUI

/// The keys that wait in a space: someone asks to read it, a key is to be
/// checked before you can write, or you are the one who waits.
struct SpaceKeysView: View {
    let model: ManagerModel
    let folder: FolderModel

    var body: some View {
        if folder.isTakenOff {
            Banner(text: Text(.spaceTakenOff), kind: .warning).padding(.bottom, 20)
        }
        if let keys = folder.keys, keys.yoursWaiting != nil || !(keys.requests + keys.toCheck).isEmpty {
            VStack(alignment: .leading, spacing: 0) {
                if let mine = keys.yoursWaiting {
                    waiting(mine)
                }
                ForEach(keys.requests, id: \.key.fingerprint) { offer in
                    line(offer, text: .spaceRequest(name: Formats.name(of: offer.key.userId)), button: .spaceRequestCheck)
                }
                ForEach(keys.toCheck, id: \.key.fingerprint) { offer in
                    line(offer, text: .spaceToCheck(name: Formats.name(of: offer.key.userId)), button: .spaceRequestCheck)
                }
            }
            .padding(.bottom, 12)
        }
    }

    private func line(_ offer: KeyOffer, text: LocalizedStringResource, button: LocalizedStringResource) -> some View {
        HStack(spacing: 14) {
            Avatar(name: Formats.name(of: offer.key.userId), size: 34)
            Text(text)
                .font(Theme.sans(14))
                .foregroundStyle(Color.ink)
                .fixedSize(horizontal: false, vertical: true)
                .frame(maxWidth: .infinity, alignment: .leading)
            ActionButton(title: button, size: .small) { model.check(offer) }
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 12)
        .background(Color.surface)
        .overlay(alignment: .leading) { Rectangle().fill(Color.warning).frame(width: 4) }
        .padding(.bottom, 16)
    }

    /// You joined: the names are here, the secrets wait for someone to check
    /// your key. What they will ask you to read is right there.
    private func waiting(_ key: KeyInfo) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            Text(.spaceWaitingTitle).font(Theme.sans(15, weight: .semibold)).foregroundStyle(Color.ink)
            Text(.spaceWaitingDetail)
                .font(Theme.sans(13.5))
                .foregroundStyle(Color.ink)
                .lineSpacing(2)
                .fixedSize(horizontal: false, vertical: true)
            VStack(alignment: .leading, spacing: 4) {
                ForEach(Formats.fingerprintLines(key.fingerprint), id: \.self) { line in
                    Text(verbatim: line)
                        .font(Theme.mono(19, weight: .medium))
                        .foregroundStyle(Color.ink)
                        .textSelection(.enabled)
                }
            }
            .padding(.top, 2)
        }
        .padding(.horizontal, 18)
        .padding(.vertical, 16)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Color.surface)
        .overlay(alignment: .leading) { Rectangle().fill(Color.warning).frame(width: 4) }
        .padding(.bottom, 20)
    }
}

/// Where a space lives and who can reach it. Reaching is seeing the names;
/// reading is having a key in the list above.
struct SpaceStateView: View {
    let model: ManagerModel
    let folder: FolderModel

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            SystemLabel(.spaceRepositoryLabel)
                .padding(.top, 28)
                .padding(.bottom, 8)
            VStack(alignment: .leading, spacing: 0) {
                state.padding(.horizontal, 16).padding(.vertical, 14)
                if folder.repository != nil {
                    Rule()
                    members.padding(.horizontal, 16).padding(.vertical, 14)
                }
                Rule()
                notice.padding(.horizontal, 16).padding(.vertical, 12)
                Rule()
                HStack(spacing: 14) {
                    Text(.spaceLeaveHint)
                        .font(Theme.sans(13))
                        .foregroundStyle(Color.secondaryInk)
                        .fixedSize(horizontal: false, vertical: true)
                    Spacer(minLength: 0)
                    ActionButton(title: .spaceLeave, kind: .secondary, size: .small) { model.askLeaveSpace() }
                }
                .padding(.horizontal, 16)
                .padding(.vertical, 12)
            }
            .border(Color.hairline, width: 1)
        }
    }

    /// The same switch as in the settings, where one thinks of it.
    private var notice: some View {
        let notices = model.services.notices
        return HStack(spacing: 14) {
            VStack(alignment: .leading, spacing: 3) {
                Text(.spaceNotice).font(Theme.sans(14.5, weight: .semibold)).foregroundStyle(Color.ink)
                Text(notices.isBlocked ? .settingsNoticeBlocked : .spaceNoticeDetail)
                    .font(Theme.sans(13))
                    .foregroundStyle(Color.secondaryInk)
                    .fixedSize(horizontal: false, vertical: true)
            }
            Spacer(minLength: 0)
            Switch(
                isOn: Binding(
                    get: { notices.isOn(.changes) }, set: { wanted in Task { await notices.set(.changes, on: wanted) } }),
                label: .spaceNotice)
        }
    }

    private var state: some View {
        let summary = SyncSummary(badge: folder.badge, lastSync: folder.status?.lastSync)
        return HStack(spacing: 14) {
            SyncDot(badge: folder.badge)
            VStack(alignment: .leading, spacing: 3) {
                HStack(spacing: 8) {
                    Text(folder.status?.upstream == nil ? .spaceNotLinked : summary.title)
                        .font(Theme.sans(14.5, weight: .semibold))
                    if let detail = summary.detail, folder.status?.upstream != nil {
                        Text(detail).font(Theme.sans(13)).foregroundStyle(Color.secondaryInk)
                    }
                }
                .foregroundStyle(Color.ink)
                Text(verbatim: folder.status?.remoteUrl.map(Formats.remote) ?? String(localized: .spaceNotLinkedDetail))
                    .font(folder.status?.remoteUrl == nil ? Theme.sans(13) : Theme.mono(12, weight: .regular))
                    .foregroundStyle(Color.secondaryInk)
                    .lineLimit(1)
                    .truncationMode(.middle)
            }
            Spacer(minLength: 0)
            if folder.status?.upstream == nil {
                ActionButton(title: .spaceLink, size: .small) { model.openAddSpace(.share) }
            } else if folder.repository != nil {
                ActionButton(title: .spaceOpenGithub, kind: .secondary, size: .small) { model.openRepository() }
            }
        }
    }

    private var members: some View {
        HStack(alignment: .top, spacing: 14) {
            VStack(alignment: .leading, spacing: 6) {
                Text(.spaceMembers).font(Theme.sans(14.5, weight: .semibold)).foregroundStyle(Color.ink)
                if let failure = folder.membersFailure {
                    Text(failure.title).font(Theme.sans(13)).foregroundStyle(Color.secondaryInk)
                } else {
                    ForEach(folder.members, id: \.login) { member in
                        HStack(spacing: 8) {
                            Text(verbatim: member.login).font(Theme.mono(12.5, weight: .regular)).foregroundStyle(Color.ink)
                            if member.isPending { Tag(text: .spaceInvited) }
                        }
                    }
                }
            }
            Spacer(minLength: 0)
            if folder.canAddPerson {
                ActionButton(title: .spaceInvite, kind: .secondary, size: .small) { model.openInvite() }
            }
        }
    }
}
