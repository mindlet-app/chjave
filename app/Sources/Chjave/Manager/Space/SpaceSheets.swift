import ChjaveCore
import SwiftUI

/// Sharing a folder through its own repository, or joining one. The same
/// sheet for both: a person who was told "add the space" does not know yet
/// which side they are on.
struct AddSpaceSheet: View {
    enum FieldID: Hashable { case folder, repository, address, login, name }

    let model: ManagerModel
    @Bindable var add: AddSpaceModel
    @FocusState private var focus: FieldID?
    @State private var caret: TextSelection?

    var body: some View {
        SheetFrame(kicker: .spaceKicker, title: Text(title), width: 660, focused: focus) {
            Segmented(options: [(.share, .spaceModeShare), (.join, .spaceModeJoin)], selection: $add.mode)
            switch add.mode {
            case .share: share
            case .join: join
            }
            if let failure = add.failure { Banner(failure) }
        } info: {
            if add.isWorking {
                Text(.spaceWorking).font(Theme.sans(12)).foregroundStyle(Color.secondaryInk)
            }
        } buttons: {
            ActionButton(title: .editCancel, kind: .secondary, key: "ESC") { model.closeSheet() }.disabled(add.isWorking)
            ActionButton(title: add.mode == .share ? .spaceShareConfirm : .spaceJoinConfirm, key: "⌘↵") { model.confirmAddSpace() }
                .disabled(!add.canConfirm)
        }
        .disabled(add.isWorking)
        .onAppear { focus = add.mode == .share && add.folder.isEmpty ? .folder : nil }
        .onChange(of: add.folder) { add.suggestRepository() }
        .onChange(of: add.address) { add.suggestName() }
        .onChange(of: add.completionCount) { focus = .folder }
    }

    private var title: LocalizedStringResource { add.mode == .share ? .spaceShareTitle : .spaceJoinTitle }

    // MARK: Sharing

    @ViewBuilder
    private var share: some View {
        words(.spaceShareDetail)
        VStack(alignment: .leading, spacing: 8) {
            Field(
                .spaceShareFolder, text: $add.folder, prompt: "societe", mono: true, error: problem,
                help: add.trimmedFolder.isEmpty || problem != nil
                    ? nil : add.entryCount == 0 ? .spaceShareNewFolder : .spaceShareCount(count: add.entryCount),
                id: .folder, focus: $focus)
            let completions = add.completions
            if !completions.isEmpty {
                HStack(spacing: 6) {
                    ForEach(completions, id: \.self) { path in
                        Button {
                            add.complete(with: path)
                        } label: {
                            Text(verbatim: path)
                                .font(Theme.mono(12))
                                .lineLimit(1)
                                .foregroundStyle(Color.ink)
                                .padding(.horizontal, 6)
                                .padding(.vertical, 3)
                                .border(Color.ink, width: 1)
                                .contentShape(Rectangle())
                        }
                        .buttonStyle(PressedStyle())
                    }
                    Spacer(minLength: 0)
                }
            }
        }
        Rule()
        VStack(alignment: .leading, spacing: 8) {
            SystemLabel(.spaceWhere)
            Segmented(options: [(.github, .spacePlaceGithub), (.address, .spacePlaceAddress)], selection: $add.place)
        }
        if add.place == .github { gitHub } else { address(help: .spaceAddressHelpShare) }
    }

    @ViewBuilder
    private var gitHub: some View {
        if let state = add.gitHub {
            if state.account == nil {
                Banner(state.isInstalled ? .spaceGithubSignIn : .spaceGithubMissing, kind: .warning)
            } else {
                HStack(alignment: .top, spacing: 14) {
                    VStack(alignment: .leading, spacing: 6) {
                        SystemLabel(.spaceOwner)
                        OwnerPicker(owners: state.owners, selection: $add.owner)
                    }
                    .frame(width: 200)
                    Field(
                        .spaceRepository, text: Binding { add.repository } set: { add.nameRepository($0) }, mono: true,
                        help: .spaceRepositoryHelp, id: .repository, focus: $focus)
                }
                Field(
                    .spaceInviteLogin, text: $add.login, prompt: "camille", mono: true, help: .spaceInviteLoginHelp,
                    id: .login, focus: $focus)
            }
        } else {
            words(.spaceGithubAsking)
        }
    }

    // MARK: Joining

    @ViewBuilder
    private var join: some View {
        words(.spaceJoinDetail)
        if add.gitHub == nil {
            words(.spaceGithubAsking)
        } else if !add.invitations.isEmpty {
            VStack(alignment: .leading, spacing: 0) {
                SystemLabel(.spaceInvitations(count: add.invitations.count)).padding(.bottom, 8)
                Rule(strong: true)
                ForEach(add.invitations, id: \.id) { invitation in
                    ChoiceRow(
                        title: invitation.repository, detail: .spaceInvitedBy(login: invitation.from),
                        isOn: add.invitation?.id == invitation.id
                    ) { add.choose(invitation) }
                }
                ChoiceRow(title: String(localized: .spaceOtherAddress), detail: nil, isOn: add.invitation == nil) {
                    add.choose(nil)
                }
            }
        }
        if add.gitHub != nil, add.invitation == nil { address(help: .spaceAddressHelpJoin) }
        Field(
            .spaceJoinName, text: Binding { add.name } set: { add.nameFolder($0) }, mono: true, error: problem,
            help: .spaceJoinNameHelp, id: .name, focus: $focus)
        Banner(.spaceJoinThen)
    }

    // MARK: Both

    private func address(help: LocalizedStringResource) -> some View {
        Field(
            .spaceAddress, text: $add.address, prompt: "git@gitlab.com:societe/pass.git", mono: true, help: help,
            id: .address, focus: $focus)
    }

    private func words(_ text: LocalizedStringResource) -> some View {
        Text(text)
            .font(Theme.sans(14))
            .foregroundStyle(Color.ink)
            .lineSpacing(2)
            .fixedSize(horizontal: false, vertical: true)
    }

    private var problem: LocalizedStringResource? {
        switch add.problem {
        case .invalidName: .editPathInvalid
        case .taken: .spaceNameTaken
        case .insideSpace: .spaceOverlaps
        case nil: nil
        }
    }
}

/// Who owns the new repository: the account, or one of its organizations.
private struct OwnerPicker: View {
    let owners: [String]
    @Binding var selection: String

    var body: some View {
        Menu {
            ForEach(owners, id: \.self) { owner in
                Button(owner) { selection = owner }
            }
        } label: {
            HStack(spacing: 8) {
                Text(verbatim: selection).font(Theme.mono(14, weight: .regular)).foregroundStyle(Color.ink).lineLimit(1)
                Spacer(minLength: 0)
                Icon(.Icons.down, size: 12).foregroundStyle(Color.secondaryInk)
            }
            .padding(.horizontal, 12)
            .padding(.vertical, 9)
            .frame(minHeight: 38)
            .background(Color.surface)
            .border(Color.hairline, width: 1)
            .contentShape(Rectangle())
        }
        .menuStyle(.button)
        .buttonStyle(PressedStyle())
        .menuIndicator(.hidden)
    }
}

/// One line to choose among a few, with what it is under its name.
private struct ChoiceRow: View {
    let title: String
    let detail: LocalizedStringResource?
    let isOn: Bool
    let choose: () -> Void

    var body: some View {
        Button(action: choose) {
            VStack(spacing: 0) {
                HStack(spacing: 12) {
                    Rectangle()
                        .fill(isOn ? Color.inverse : Color.clear)
                        .frame(width: 8, height: 8)
                        .padding(4)
                        .border(Color.ink, width: 1)
                    VStack(alignment: .leading, spacing: 2) {
                        Text(verbatim: title).font(Theme.sans(14, weight: .medium)).foregroundStyle(Color.ink)
                        if let detail {
                            Text(detail).font(Theme.sans(12.5)).foregroundStyle(Color.secondaryInk)
                        }
                    }
                    Spacer(minLength: 0)
                }
                .padding(.vertical, 10)
                .padding(.horizontal, 4)
                Rule()
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(PressedStyle())
        .accessibilityAddTraits(isOn ? .isSelected : [])
    }
}

/// The GitHub login of someone who joins a space.
struct InviteSheet: View {
    let model: ManagerModel
    @Bindable var invite: InviteModel
    @FocusState private var focus: Bool?

    var body: some View {
        SheetFrame(kicker: .spaceInviteKicker(folder: invite.folder), title: Text(.spaceInviteTitle), width: 560) {
            Field(.spaceInviteLogin, text: $invite.login, prompt: "camille", mono: true, id: true, focus: $focus)
            Text(.spaceInviteThen)
                .font(Theme.sans(13.5))
                .foregroundStyle(Color.secondaryInk)
                .lineSpacing(2)
                .fixedSize(horizontal: false, vertical: true)
            if let failure = invite.failure { Banner(failure) }
        } info: {
            Text(verbatim: "github.com/" + invite.repository)
                .font(Theme.mono(11, weight: .regular))
                .foregroundStyle(Color.secondaryInk)
                .lineLimit(1)
        } buttons: {
            ActionButton(title: .editCancel, kind: .secondary, key: "ESC") { model.closeSheet() }
            ActionButton(title: .spaceInvite, key: "↵") { model.confirmInvite() }.disabled(!invite.canConfirm)
        }
        .onAppear { focus = true }
    }
}

/// Taking a space off this Mac. Same rule as deleting: `⌘⌫` confirms.
struct LeaveSpaceSheet: View {
    let model: ManagerModel
    let leave: LeaveSpaceModel

    var body: some View {
        SheetFrame(kicker: .spaceKicker, title: Text(.spaceLeaveTitle(folder: leave.folder)), width: 560) {
            // Once the repository did not answer, nobody knows what it keeps.
            if !leave.canLeaveAnyway {
                Text(.spaceLeaveDetail(count: leave.entryCount))
                    .font(Theme.sans(14.5))
                    .foregroundStyle(Color.ink)
                    .lineSpacing(2)
                    .fixedSize(horizontal: false, vertical: true)
            }
            if let failure = leave.failure { Banner(failure) }
            if leave.canLeaveAnyway, !leave.isUnsent {
                Text(.spaceLeaveAnywayDetail(count: leave.entryCount))
                    .font(Theme.sans(14.5, weight: .semibold))
                    .foregroundStyle(Color.ink)
                    .lineSpacing(2)
                    .fixedSize(horizontal: false, vertical: true)
            }
        } info: {
            EmptyView()
        } buttons: {
            ActionButton(title: .editCancel, kind: .secondary, key: "ESC") { model.closeSheet() }.disabled(leave.isWorking)
            ActionButton(title: leave.canLeaveAnyway ? .spaceLeaveAnyway : .spaceLeave, kind: .danger, key: "⌘⌫") { model.confirmLeaveSpace() }.disabled(leave.isWorking)
        }
    }
}
