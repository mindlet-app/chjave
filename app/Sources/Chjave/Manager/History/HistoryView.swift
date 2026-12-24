import ChjaveCore
import SwiftUI

/// The middle column while the versions of an entry are open: one line per
/// version, the newest on top. `ESC` goes back to the entry.
struct HistoryListView: View {
    let model: ManagerModel
    let history: HistoryModel
    @Environment(\.listWidth) private var width

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 10) {
                Text(.historyTitle).font(Theme.sans(15, weight: .semibold)).foregroundStyle(Color.ink)
                if !history.isLoading { SystemLabel(.historyCount(count: history.versions.count)) }
                Spacer(minLength: 4)
            }
            .padding(.leading, 16)
            .padding(.trailing, 12)
            .frame(height: 48)
            Rule()
            Button {
                model.closeHistory()
            } label: {
                HStack(spacing: 8) {
                    KeyCap(key: "ESC")
                    SystemLabel(.historyBack(path: history.entry.path))
                    Spacer(minLength: 0)
                }
                .padding(.horizontal, 16)
                .frame(height: 38)
                .background(Color.surface)
                .contentShape(Rectangle())
            }
            .buttonStyle(PressedStyle())
            Rule()
            ScrollViewReader { scroller in
                ScrollView {
                    LazyVStack(spacing: 0) {
                        ForEach(Array(history.versions.enumerated()), id: \.element.commit.id) { index, version in
                            VersionRow(history: history, index: index, version: version)
                                .contentShape(Rectangle())
                                .onTapGesture { history.select(index) }
                        }
                        if !history.versions.isEmpty {
                            Text(.historyExplained)
                                .font(Theme.sans(13))
                                .foregroundStyle(Color.secondaryInk)
                                .lineSpacing(3)
                                .fixedSize(horizontal: false, vertical: true)
                                .frame(maxWidth: .infinity, alignment: .leading)
                                .padding(16)
                        }
                    }
                }
                .scrollIndicators(.never)
                .onChange(of: history.selection) { scroller.scrollTo(history.selected?.commit.id) }
            }
            if let failure = history.failure {
                Banner(failure).padding(16)
            }
        }
        .frame(width: width)
        .frame(maxHeight: .infinity, alignment: .top)
        .overlay(alignment: .trailing) { Rectangle().fill(Color.hairline).frame(width: 1) }
    }
}

/// A version in the list: when, who, and what it changed.
private struct VersionRow: View {
    let history: HistoryModel
    let index: Int
    let version: Version

    var body: some View {
        let isSelected = history.selection == index
        let ink = isSelected ? Color.onHighlight : Color.ink
        let quiet = isSelected ? Color.onHighlight : Color.secondaryInk
        VStack(spacing: 0) {
            HStack(alignment: .top, spacing: 8) {
                VStack(alignment: .leading, spacing: 4) {
                    Text(verbatim: Formats.moment(version.commit.date))
                        .font(Theme.sans(14, weight: .medium))
                        .foregroundStyle(ink)
                        .frame(height: 20)
                    HStack(spacing: 8) {
                        Avatar(name: version.commit.author, size: 18, solid: history.isMine(version), onSelection: isSelected)
                        Text(verbatim: VersionWords.who(version, in: history) + " · " + VersionWords.summary(of: version))
                            .font(Theme.sans(12.5))
                            .foregroundStyle(quiet)
                            .lineLimit(1)
                            .truncationMode(.tail)
                    }
                }
                Spacer(minLength: 4)
                if index == 0 {
                    SystemLabel(.historyCurrent, color: ink)
                        .padding(.horizontal, 6)
                        .padding(.vertical, 2)
                        .border(ink, width: 1)
                }
                Text(verbatim: "v\(history.number(of: index))")
                    .font(Theme.mono(11, weight: .regular))
                    .foregroundStyle(quiet)
                    .frame(height: 20)
            }
            .padding(.leading, 16)
            .padding(.trailing, 12)
            .padding(.vertical, 10)
            .background(isSelected ? Color.highlight : Color.clear)
            Rule()
        }
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(isSelected ? .isSelected : [])
    }
}

/// How a version is said: by whom, and what it changed.
@MainActor
enum VersionWords {
    static func who(_ version: Version, in history: HistoryModel) -> String {
        history.isMine(version) ? String(localized: .detailYou) : Formats.name(of: version.commit.author)
    }

    /// "password and notes", "created", "renamed from perso/github".
    static func summary(of version: Version) -> String {
        let change = describeChange(commit: version.commit)
        let fields = ListFormatter.localizedString(byJoining: change.fields.compactMap(field))
        switch change.kind {
        case .added: return String(localized: .historyAdded)
        case .edited: return fields.isEmpty ? String(localized: .historyEdited) : fields
        case .renamed: return String(localized: .historyRenamed(previous: change.previous))
        case .restored: return String(localized: .historyRestored(fields: fields))
        case .settled: return String(localized: .historySettled)
        case .imported: return String(localized: .historyImported)
        case .shared: return String(localized: .historyShared(person: change.previous))
        case .unshared: return String(localized: .historyUnshared(person: change.previous))
        case .removed, .opened, .joined, .left, .other, .fileAdded, .fileReplaced, .fileRemoved, .fileRenamed:
            return version.commit.message
        }
    }

    static func field(_ name: String) -> String? {
        switch name {
        case "password": String(localized: .historyFieldPassword)
        case "username": String(localized: .historyFieldUsername)
        case "url": String(localized: .historyFieldUrl)
        case "otp": String(localized: .historyFieldOtp)
        case "env": String(localized: .historyFieldEnv)
        case "expires": String(localized: .historyFieldExpires)
        case "notes": String(localized: .historyFieldNotes)
        default: nil
        }
    }
}

/// The right column while the versions are open: what the version looked
/// at brought, and how it differs from today, field by field. An old
/// password is "different", never shown unless asked.
struct VersionDetailView: View {
    let model: ManagerModel
    let history: HistoryModel

    var body: some View {
        VStack(spacing: 0) {
            if let version = history.selected {
                DetailHead(
                    kicker: Text(.historyKicker(path: history.entry.path, number: history.number(of: history.selection), count: history.versions.count)),
                    title: Formats.moment(version.commit.date)
                ) {
                    if !history.isCurrent, history.selectedSecret != nil {
                        ActionButton(title: .historyRestore, kind: .secondary, size: .small, key: "⌘⇧R") {
                            model.askRestore()
                        }
                    }
                }
                ScrollView {
                    VStack(alignment: .leading, spacing: 0) {
                        brought(version)
                        switch history.state {
                        case .loaded(let old): comparison(old)
                        case .failed(let failure): Banner(failure).padding(.top, 24)
                        case .loading: EmptyView()
                        }
                    }
                    .padding(.leading, 28)
                    .padding(.trailing, 24)
                    .padding(.bottom, 24)
                }
                .scrollIndicators(.never)
                .scrollBounceBehavior(.basedOnSize)
                commitLine(version)
            } else if !history.isLoading {
                Message(label: .historyTitle, title: .historyNoneTitle, detail: .historyNoneDetail)
                Spacer(minLength: 0)
            } else {
                Spacer(minLength: 0)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
    }

    private func brought(_ version: Version) -> some View {
        VStack(alignment: .leading, spacing: 10) {
            SystemLabel(.historyBrought)
            HStack(spacing: 10) {
                Text(verbatim: VersionWords.summary(of: version).capitalizedFirst)
                    .font(Theme.sans(15))
                    .foregroundStyle(Color.ink)
                    .lineLimit(2)
                Spacer(minLength: 12)
                Avatar(name: version.commit.author, solid: history.isMine(version))
                Text(.historyBy(who: VersionWords.who(version, in: history)))
                    .font(Theme.sans(13))
                    .foregroundStyle(Color.secondaryInk)
            }
            .padding(.horizontal, 16)
            .padding(.vertical, 12)
            .background(Color.surface)
            .border(Color.hairline, width: 1)
        }
        .padding(.top, 20)
    }

    @ViewBuilder
    private func comparison(_ old: SecretData) -> some View {
        if history.isCurrent {
            Text(.historyIsCurrent)
                .font(Theme.sans(13))
                .foregroundStyle(Color.secondaryInk)
                .padding(.top, 24)
        } else if let current = history.current {
            VStack(alignment: .leading, spacing: 0) {
                SystemLabel(.historyCompared).padding(.bottom, 14)
                HStack(spacing: 16) {
                    SystemLabel(.historyColumnField).frame(width: 110, alignment: .leading)
                    SystemLabel(.historyColumnThen).frame(maxWidth: .infinity, alignment: .leading)
                    SystemLabel(.historyColumnToday(number: history.versions.count)).frame(maxWidth: .infinity, alignment: .leading)
                    Color.clear.frame(width: 96)
                }
                .padding(.bottom, 8)
                Rule(strong: true)
                let differences = history.differences
                ForEach(rows(old, current), id: \.self) { field in
                    CompareRow(
                        model: model, history: history, field: field, old: old, current: current,
                        isDifferent: differences.contains(field))
                    Rule()
                }
            }
            .padding(.top, 28)
        }
    }

    /// The fields worth a line: the usual ones, and those of a secret for
    /// developers when either version has them.
    private func rows(_ old: SecretData, _ current: SecretData) -> [String] {
        HistoryModel.fields.filter { field in
            guard field == "env" || field == "expires" else { return true }
            return !HistoryModel.value(of: field, in: old).isEmpty || !HistoryModel.value(of: field, in: current).isEmpty
        }
    }

    private func commitLine(_ version: Version) -> some View {
        HStack(spacing: 10) {
            SystemLabel(.historyCommit)
            Text(verbatim: String(version.commit.id.prefix(7)))
                .font(Theme.mono(12))
                .foregroundStyle(Color.ink)
            Text(verbatim: version.commit.message)
                .font(Theme.mono(12, weight: .regular))
                .foregroundStyle(Color.secondaryInk)
                .lineLimit(1)
                .truncationMode(.middle)
            Spacer(minLength: 12)
            KeyHintButton(key: "⌘⇧C", label: .historyCopyCommit) { model.copyCommitId() }
        }
        .padding(.leading, 28)
        .padding(.trailing, 24)
        .frame(height: 40)
        .background(Color.surface)
        .overlay(alignment: .top) { Rule() }
    }
}

/// One field, then and today, and whether it changed.
private struct CompareRow: View {
    let model: ManagerModel
    let history: HistoryModel
    let field: String
    let old: SecretData
    let current: SecretData
    let isDifferent: Bool

    var body: some View {
        HStack(alignment: .top, spacing: 16) {
            SystemLabel(label).frame(width: 110, alignment: .leading).padding(.top, 3)
            VStack(alignment: .leading, spacing: 8) {
                value(old, isThen: true)
                if field == "password", isDifferent {
                    // Side by side, or one under the other in a narrow window.
                    ViewThatFits(in: .horizontal) {
                        HStack(spacing: 16) { actions }
                        VStack(alignment: .leading, spacing: 8) { actions }
                    }
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            value(current, isThen: false).frame(maxWidth: .infinity, alignment: .leading)
            Group {
                if isDifferent {
                    Text(.historyDifferent)
                        .font(Theme.mono(10.5))
                        .textCase(.uppercase)
                        .kerning(0.84)
                        .foregroundStyle(Color.onInverse)
                        .padding(.horizontal, 6)
                        .padding(.vertical, 3)
                        .background(Color.inverse)
                } else {
                    SystemLabel(.historySame)
                }
            }
            .frame(width: 96, alignment: .trailing)
            .padding(.top, 2)
        }
        .padding(.vertical, 14)
    }

    @ViewBuilder
    private var actions: some View {
        RowAction(
            label: history.isRevealed ? .detailHide : .detailReveal, key: "⌘R",
            icon: history.isRevealed ? .Icons.eyeoff : .Icons.eye
        ) { history.toggleReveal() }
        RowAction(label: .detailCopy, key: "↵", icon: .Icons.copy) { model.copyVersionPassword() }
    }

    private var label: LocalizedStringResource {
        switch field {
        case "password": old.isDevSecret ? .detailValue : .detailPassword
        case "username": .detailUsername
        case "url": .detailUrl
        case "otp": .detailOtp
        case "env": .historyFieldEnv
        case "expires": .historyFieldExpires
        default: .detailNotes
        }
    }

    @ViewBuilder
    private func value(_ secret: SecretData, isThen: Bool) -> some View {
        let text = HistoryModel.value(of: field, in: secret).trimmingCharacters(in: .whitespacesAndNewlines)
        if field == "password" {
            if isThen, history.isRevealed {
                Text(verbatim: text).font(Theme.mono(14)).foregroundStyle(Color.ink).textSelection(.enabled)
            } else {
                Text(verbatim: String(repeating: "•", count: 6))
                    .font(Theme.sans(16))
                    .kerning(2.5)
                    .lineLimit(1)
                    .foregroundStyle(Color.ink)
                    .accessibilityLabel(Text(.detailPassword))
            }
        } else if text.isEmpty {
            Text(verbatim: "—").font(Theme.sans(14)).foregroundStyle(Color.tertiaryInk)
        } else if field == "otp" {
            // The secret of the code is never shown: only whose code it is.
            Text(verbatim: !isThen && !isDifferent ? String(localized: .historySameKey) : HistoryModel.otpName(text))
                .font(Theme.sans(14)).foregroundStyle(Color.ink)
        } else {
            Text(verbatim: text)
                .font(Theme.sans(14))
                .foregroundStyle(Color.ink)
                .lineSpacing(3)
                .textSelection(.enabled)
                .fixedSize(horizontal: false, vertical: true)
        }
    }
}

/// The confirmation before fields of an old version come back. It never
/// rewrites history: it makes a new version, and says so.
struct RestoreSheet: View {
    let model: ManagerModel
    @Bindable var history: HistoryModel

    var body: some View {
        let day = history.selected.map { Formats.day($0.commit.date) } ?? ""
        let next = history.versions.count + 1
        SheetFrame(
            kicker: .historyRestoreKicker(path: history.entry.path, number: history.number(of: history.selection)),
            title: Text(.historyRestoreTitle(day: day)), width: 640
        ) {
            Text(.historyRestoreLead(next: next, current: history.versions.count))
                .font(Theme.sans(14))
                .foregroundStyle(Color.ink)
                .lineSpacing(4)
                .fixedSize(horizontal: false, vertical: true)
            VStack(alignment: .leading, spacing: 12) {
                SystemLabel(.historyRestoreWhat(day: day))
                ForEach(history.differences, id: \.self) { field in
                    HStack(spacing: 16) {
                        Checkbox(isOn: binding(field), label: label(field))
                            .frame(width: 170, alignment: .leading)
                        Text(history.fieldsToRestore.contains(field) ? .historyRestoreBack : .historyRestoreKeep)
                            .font(Theme.sans(13))
                            .foregroundStyle(Color.secondaryInk)
                    }
                }
                if history.differences.count < HistoryModel.fields.count {
                    Rule()
                    Text(.historyRestoreRestSame)
                        .font(Theme.sans(12.5))
                        .foregroundStyle(Color.secondaryInk)
                }
            }
            .padding(16)
            .background(Color.surface)
            .border(Color.hairline, width: 1)
            if history.fieldsToRestore.contains("password") {
                Banner(.historyRestoreSite, kind: .warning)
            }
            if let failure = history.restoreFailure {
                Banner(failure)
            }
        } info: {
            EmptyView()
        } buttons: {
            ActionButton(title: .editCancel, kind: .secondary, key: "ESC") { model.closeSheet() }
            ActionButton(title: .historyRestoreConfirm(next: next), key: "⌘↵") { model.confirmRestore() }
                .disabled(history.fieldsToRestore.isEmpty || history.isRestoring)
        }
    }

    private func binding(_ field: String) -> Binding<Bool> {
        Binding(
            get: { history.fieldsToRestore.contains(field) },
            set: { isOn in
                if isOn { history.fieldsToRestore.insert(field) } else { history.fieldsToRestore.remove(field) }
            })
    }

    private func label(_ field: String) -> LocalizedStringResource {
        switch field {
        case "password": .historyFieldPasswordTitle
        case "username": .historyFieldUsernameTitle
        case "url": .historyFieldUrlTitle
        case "otp": .historyFieldOtpTitle
        case "env": .historyFieldEnvTitle
        case "expires": .historyFieldExpiresTitle
        default: .historyFieldNotesTitle
        }
    }
}

extension String {
    /// "password and notes" → "Password and notes".
    var capitalizedFirst: String {
        prefix(1).uppercased() + dropFirst()
    }
}
