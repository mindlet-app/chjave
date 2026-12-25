import ChjaveCore
import ChjaveKit
import SwiftUI

/// The right column: everything about the selected entry, in the order of
/// the file. Each field carries its action and its key.
struct DetailView: View {
    let model: ManagerModel

    private var detail: DetailModel { model.detail }

    var body: some View {
        VStack(spacing: 0) {
            if let entry = detail.entry {
                DetailHead(kicker: Text(verbatim: entry.folder.isEmpty ? "/" : entry.folder + " /"), title: entry.name) {
                    FavoriteButton(isOn: model.selectedEntry?.isFavorite == true) { model.toggleFavorite() }
                    if detail.secret != nil {
                        ActionButton(title: .detailEdit, kind: .secondary, size: .small, key: "⌘E") { model.beginEdit() }
                    }
                }
                switch detail.state {
                case .loaded(let secret):
                    ScrollViewReader { scroll in
                        ScrollView { fields(secret, entry: entry) }
                            .scrollIndicators(.never)
                            .scrollBounceBehavior(.basedOnSize)
                            .onChange(of: model.files.selection) { _, name in
                                if let name { scroll.scrollTo(name) }
                            }
                    }
                    MetaBlock(entry: entry, detail: detail, ownKeys: model.setup.health?.secretKeys ?? []) {
                        model.openHistory()
                    }
                case .failed(let failure):
                    Message(failure)
                    Spacer(minLength: 0)
                case .loading, .empty:
                    Spacer(minLength: 0)
                }
            } else {
                placeholder
                Spacer(minLength: 0)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
        .contentShape(Rectangle())
        .takesFiles(model)
    }

    /// What the column says when no entry is selected.
    @ViewBuilder
    private var placeholder: some View {
        if let failure = model.vault.failure {
            Message(Failure(failure))
        } else if !model.vault.isLoaded {
            EmptyView()
        } else if !model.filter.isEmpty {
            Message(label: .emptyNoMatchLabel, title: .emptyNoMatchTitle(query: model.filter), detail: .emptyNoMatchDetail)
        } else if model.section == .otp {
            if let failure = model.codesFailure {
                Message(failure)
            } else if !model.isLoadingCodes {
                Message(label: .detailOtp, title: .listNoCodesTitle, detail: .listNoCodesDetail)
            }
        } else if model.section == .dev {
            Message(label: .sidebarDev, title: .listNoDevTitle, detail: .listNoDevDetail)
        } else if model.section == .recents {
            Message(label: .menuRecents, title: .listNoRecentsTitle, detail: .listNoRecentsDetail)
        } else if case .found = model.section {
            Message(label: .healthKicker, title: .healthFoundEmptyTitle, detail: .healthFoundEmptyDetail)
        } else {
            Message(label: .emptyStoreLabel, title: .emptyStoreTitle, detail: .emptyStoreWindow)
        }
    }

    private func fields(_ secret: SecretData, entry: Entry) -> some View {
        VStack(spacing: 0) {
            password(secret)
            Rule()
            if secret.isDevSecret {
                dev(secret, entry: entry)
            } else {
                account(secret)
            }
            if secret.otpUri?.nonBlank != nil {
                // Redrawn every second: the code and its countdown are live.
                TimelineView(.periodic(from: .now, by: 1)) { timeline in
                    OtpBlock(code: OtpCode.from(secret.otpUri, at: timeline.date)) { model.copyCode() }
                }
                Rule()
            }
            FieldRow(label: .detailNotes) {
                let notes = secret.notes.nonBlank
                Text(verbatim: notes ?? String(localized: .detailNoneNotes))
                    .font(Theme.sans(13))
                    .lineSpacing(3)
                    .foregroundStyle(notes == nil ? Color.secondaryInk : Color.ink)
                    .textSelection(.enabled)
                    .fixedSize(horizontal: false, vertical: true)
            } actions: {
                EmptyView()
            }
            Rule()
            FilesSection(model: model, path: entry.path)
        }
        .padding(.leading, 28)
        .padding(.trailing, 24)
        .padding(.top, 4)
    }

    /// A secret for developers: its variable, its expiry, the line that
    /// names it in a project. A username or an address only if it has one.
    @ViewBuilder
    private func dev(_ secret: SecretData, entry: Entry) -> some View {
        if let env = secret.env?.nonBlank {
            FieldRow(label: .detailEnv) {
                Text(verbatim: env)
                    .font(Theme.mono(15, weight: .regular))
                    .foregroundStyle(Color.ink)
                    .lineLimit(1)
                    .textSelection(.enabled)
                    .frame(height: 22)
            } actions: {
                RowAction(label: .detailExport, key: "⌘⇧E", icon: .Icons.terminal) { model.copyExport() }
            }
            Rule()
        }
        if let expires = secret.expires?.nonBlank {
            FieldRow(label: .detailExpires) {
                ExpiryValue(expires: expires)
            } actions: {
                EmptyView()
            }
            Rule()
        }
        if let env = secret.env?.nonBlank {
            FieldRow(label: .detailReference) {
                Text(verbatim: Formats.reference(variable: env, path: entry.path))
                    .font(Theme.mono(13, weight: .regular))
                    .foregroundStyle(Color.ink)
                    .lineLimit(1)
                    .truncationMode(.middle)
                    .textSelection(.enabled)
                    .frame(height: 22)
            } actions: {
                RowAction(label: .detailCopy, key: "⌘⇧C", icon: .Icons.copy) { model.copyReference() }
            }
            Rule()
        }
        if let username = secret.username?.nonBlank {
            FieldRow(label: .detailUsername) {
                value(username, none: .detailNoneUsername)
            } actions: {
                RowAction(label: .detailCopy, key: "⌘U", icon: .Icons.copy) { model.copyUsername() }
            }
            Rule()
        }
        if let url = secret.url?.nonBlank {
            FieldRow(label: .detailUrl) {
                value(url, none: .detailNoneUrl)
            } actions: {
                RowAction(label: .detailOpen, key: "⌘O", icon: .Icons.ext) { model.openAddress() }
            }
            Rule()
        }
    }

    @ViewBuilder
    private func account(_ secret: SecretData) -> some View {
        FieldRow(label: .detailUsername) {
            value(secret.username?.nonBlank, none: .detailNoneUsername)
        } actions: {
            if secret.username?.nonBlank != nil {
                RowAction(label: .detailCopy, key: "⌘U", icon: .Icons.copy) { model.copyUsername() }
            }
        }
        Rule()
        FieldRow(label: .detailUrl) {
            value(secret.url?.nonBlank, none: .detailNoneUrl)
        } actions: {
            if secret.url?.nonBlank != nil {
                RowAction(label: .detailOpen, key: "⌘O", icon: .Icons.ext) { model.openAddress() }
            }
        }
        Rule()
    }

    private func password(_ secret: SecretData) -> some View {
        // While in clear, the label counts down to the moment it masks itself.
        TimelineView(.periodic(from: .now, by: 1)) { timeline in
            let remaining = detail.reveal.until.map { max(Int($0.timeIntervalSince(timeline.date).rounded(.up)), 0) }
            FieldRow {
                HStack(spacing: 6) {
                    SystemLabel(secret.isDevSecret ? .detailValue : .detailPassword)
                    if let remaining { SystemLabel(.detailPasswordClear(seconds: remaining), color: .ink) }
                }
            } value: {
                if remaining != nil {
                    Text(verbatim: secret.password)
                        .font(Theme.mono(15))
                        .foregroundStyle(Color.ink)
                        .textSelection(.enabled)
                        .lineLimit(2)
                        .frame(minHeight: 22)
                } else {
                    Text(verbatim: String(repeating: "•", count: 12))
                        .font(Theme.sans(18))
                        .kerning(2.5)
                        .lineLimit(1)
                        .foregroundStyle(Color.ink)
                        .frame(height: 22)
                        .accessibilityLabel(Text(.detailPassword))
                }
            } actions: {
                HStack(spacing: 18) {
                    RowAction(
                        label: remaining == nil ? .detailReveal : .detailHide, key: "⌘R",
                        icon: remaining == nil ? .Icons.eye : .Icons.eyeoff
                    ) { detail.toggleReveal() }
                    RowAction(label: .detailCopy, key: "↵", icon: .Icons.copy) { model.copyPassword() }
                }
            }
        }
    }

    private func value(_ text: String?, none: LocalizedStringResource) -> some View {
        Text(verbatim: text ?? String(localized: none))
            .font(Theme.sans(15))
            .foregroundStyle(text == nil ? Color.secondaryInk : Color.ink)
            .lineLimit(1)
            .truncationMode(.middle)
            .textSelection(.enabled)
            .frame(height: 22)
    }
}

/// "1 March 2027 · in 86 days", the state in orange when it is soon and
/// in red once past.
private struct ExpiryValue: View {
    let expires: String

    var body: some View {
        // Redrawn each minute: a detail left open past midnight stays right.
        TimelineView(.periodic(from: .now, by: 60)) { timeline in
            let expiry = Expiry(expires, now: timeline.date)
            HStack(spacing: 8) {
                Text(verbatim: Formats.expiryDay(expires)).foregroundStyle(Color.ink)
                if let expiry {
                    Text(expiry.words)
                        .foregroundStyle(
                            expiry.isOverdue ? Color.danger : expiry.isDue ? Color.warning : Color.secondaryInk)
                        .fontWeight(expiry.isDue ? .semibold : .regular)
                }
            }
            .font(Theme.sans(15))
            .lineLimit(1)
            .frame(height: 22)
        }
    }
}

/// The top of the detail column: a small line, a large title, the buttons.
/// An ink line closes it. The edit form and the sync view use it too.
struct DetailHead<Buttons: View>: View {
    let kicker: Text
    let title: String
    var detail: LocalizedStringResource?
    @ViewBuilder var buttons: () -> Buttons

    var body: some View {
        VStack(spacing: 0) {
            // Beside the title, or under it when the column is narrow.
            ViewThatFits(in: .horizontal) {
                HStack(alignment: .bottom, spacing: 8) {
                    words
                    Spacer(minLength: 12)
                    buttons().fixedSize()
                }
                VStack(alignment: .leading, spacing: 12) {
                    words
                    HStack(spacing: 8) { buttons() }
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.leading, 28)
            .padding(.trailing, 24)
            .padding(.top, 18)
            .padding(.bottom, 16)
            Rule(strong: true)
        }
    }

    private var words: some View {
        VStack(alignment: .leading, spacing: 2) {
            kicker
                .font(Theme.mono(10.5))
                .textCase(.uppercase)
                .kerning(0.84)
                .foregroundStyle(Color.secondaryInk)
                .frame(height: 16)
            Text(verbatim: title)
                .font(Theme.sans(24, weight: .semibold))
                .kerning(-0.24)
                .foregroundStyle(Color.ink)
                .lineLimit(1)
                .truncationMode(.middle)
                .frame(height: 30)
            if let detail {
                Text(detail)
                    .font(Theme.sans(13))
                    .foregroundStyle(Color.secondaryInk)
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
    }
}

/// One field of the detail: its label, its value, and its actions at the
/// end of the line.
private struct FieldRow<Label: View, Value: View, Actions: View>: View {
    @ViewBuilder var label: () -> Label
    @ViewBuilder var value: () -> Value
    @ViewBuilder var actions: () -> Actions

    var body: some View {
        HStack(spacing: 20) {
            VStack(alignment: .leading, spacing: 5) {
                label().frame(height: 16)
                value()
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            // The actions are read whole: the value is what gets cut.
            actions().fixedSize()
        }
        .padding(.vertical, 13)
    }
}

extension FieldRow where Label == SystemLabel {
    init(
        label: LocalizedStringResource, @ViewBuilder value: @escaping () -> Value,
        @ViewBuilder actions: @escaping () -> Actions
    ) {
        self.init(label: { SystemLabel(label) }, value: value, actions: actions)
    }
}

/// The two-factor code, large: the one field people read and type by hand.
private struct OtpBlock: View {
    let code: OtpCode?
    let copy: () -> Void

    var body: some View {
        HStack(spacing: 20) {
            VStack(alignment: .leading, spacing: 4) {
                HStack {
                    SystemLabel(.detailOtp)
                    Spacer()
                    if let code { SystemLabel(.detailOtpChanges(seconds: Int(code.remaining))) }
                }
                .frame(height: 16)
                Text(verbatim: code?.spaced ?? "")
                    .font(Theme.mono(34))
                    .kerning(0.68)
                    .monospacedDigit()
                    .foregroundStyle(Color.ink)
                    .textSelection(.enabled)
                    .frame(height: 41)
                    .padding(.bottom, 2)
                ProgressBar(fraction: code.map { Double($0.remaining) / Double(max($0.period, 1)) } ?? 0)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            RowAction(label: .detailCopy, key: "⌘↵", icon: .Icons.copy, action: copy)
        }
        .padding(.top, 14)
        .padding(.bottom, 16)
    }
}

/// The foot of the detail: who changed the file last, who can read it,
/// and the real file, because all of this is only `pass`.
private struct MetaBlock: View {
    let entry: Entry
    let detail: DetailModel
    /// The keys whose private half is here: those are "you".
    let ownKeys: [KeyInfo]
    /// Opens the versions of the entry.
    let openHistory: () -> Void

    var body: some View {
        // On one line, or on two when the column is narrow.
        ViewThatFits(in: .horizontal) {
            HStack(alignment: .top, spacing: 32) {
                modified
                readers
                Spacer(minLength: 0)
                VStack(alignment: .trailing, spacing: 6) {
                    versions
                    file.frame(idealWidth: 150)
                }
            }
            VStack(alignment: .leading, spacing: 12) {
                HStack(alignment: .top, spacing: 16) {
                    modified
                    Spacer(minLength: 0)
                    versions.fixedSize()
                }
                HStack(alignment: .bottom, spacing: 16) {
                    readers.layoutPriority(1)
                    Spacer(minLength: 0)
                    file
                }
            }
        }
        .padding(.leading, 28)
        .padding(.trailing, 24)
        .padding(.top, 14)
        .padding(.bottom, 16)
        .frame(maxWidth: .infinity)
        .background(Color.surface)
        .overlay(alignment: .top) { Rule() }
    }

    @ViewBuilder
    private var modified: some View {
        if let last = detail.lastChange {
            column(.detailModified) {
                let isMine = last.author == detail.author
                Avatar(name: last.author, solid: isMine)
                Text(
                    .detailModifiedValue(
                        when: Formats.moment(last.date), who: isMine ? String(localized: .detailYou) : last.author))
            }
        }
    }

    @ViewBuilder
    private var readers: some View {
        if !detail.readers.isEmpty {
            column(.detailReaders) {
                HStack(spacing: 4) {
                    ForEach(detail.readers, id: \.fingerprint) { reader in
                        Avatar(name: reader.userId, solid: isOwn(reader))
                            .help(reader.userId.isEmpty ? reader.fingerprint : reader.userId)
                    }
                }
                Text(entry.folder.isEmpty ? .detailReadersRoot : .detailReadersFolder(folder: entry.folder))
            }
        }
    }

    @ViewBuilder
    private var versions: some View {
        if detail.versions.isEmpty {
            SystemLabel(verbatim: " ")
        } else {
            Button(action: openHistory) {
                HStack(spacing: 6) {
                    SystemLabel(.detailVersions(count: detail.versions.count), color: .ink)
                    KeyCap(key: "⌘Y")
                }
                .contentShape(Rectangle())
            }
            .buttonStyle(PressedStyle())
            .help(Text(.menuBarHistory))
        }
    }

    private var file: some View {
        Text(verbatim: entry.path + ".gpg")
            .font(Theme.mono(12, weight: .regular))
            .foregroundStyle(Color.secondaryInk)
            .lineLimit(1)
            .truncationMode(.head)
            .frame(height: 20)
    }

    private func column(_ label: LocalizedStringResource, @ViewBuilder content: () -> some View) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            SystemLabel(label)
            HStack(spacing: 8, content: content)
                .font(Theme.sans(12.5))
                .foregroundStyle(Color.ink)
                .lineLimit(1)
                .frame(height: 20)
        }
    }

    private func isOwn(_ reader: KeyInfo) -> Bool {
        ownKeys.contains { $0.fingerprint == reader.fingerprint }
    }
}
