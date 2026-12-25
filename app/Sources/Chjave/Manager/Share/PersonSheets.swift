import ChjaveCore
import ChjaveKit
import SwiftUI

/// `⌘⇧A`: their public key, its fingerprint read aloud by them, then the
/// folder encrypted again. The middle step is the only one that protects
/// from a false key: the fingerprint is the largest text of the window, and
/// the button stays off until the box is ticked.
struct AddPersonSheet: View {
    let model: ManagerModel
    @Bindable var add: AddPersonModel

    var body: some View {
        SheetFrame(kicker: kicker, title: title, width: 760) {
            steps
            switch add.step {
            case .key: keyStep
            case .fingerprint, .working: fingerprintStep
            }
            if let failure = add.failure {
                Banner(failure)
            }
        } info: {
            if add.step == .fingerprint {
                KeyHintButton(key: "⌘C", label: .shareCopyFingerprint) {
                    if let key = add.key {
                        NSPasteboard.general.clearContents()
                        NSPasteboard.general.setString(key.fingerprint, forType: .string)
                    }
                }
            }
        } buttons: {
            ActionButton(title: .editCancel, kind: .secondary, key: "ESC") { model.closeSheet() }
                .disabled(add.step == .working)
            if add.step != .key {
                ActionButton(title: confirmTitle, key: "⌘↵") { model.confirmAddPerson() }
                    .disabled(!add.canConfirm)
            }
        }
    }

    private var kicker: LocalizedStringResource { .shareAddKicker(folder: add.folder) }

    private var title: Text {
        switch add.step {
        case .key: Text(.shareAddKeyTitle(folder: add.folder + "/"))
        // "de Camille", "d’Ada".
        case .fingerprint:
            "aeiouyhàâéèêëîïôûAEIOUYHÉÈÊÎÔ".contains(add.firstName.first ?? "x")
                ? Text(.shareAddFingerprintTitleVowel(name: add.firstName))
                : Text(.shareAddFingerprintTitle(name: add.firstName))
        case .working: Text(.shareAddWorkingTitle(count: add.entryCount))
        }
    }

    private var confirmTitle: LocalizedStringResource {
        add.isMissingKey ? .shareAddLearn : .shareAddConfirm(count: add.entryCount, keys: add.people.count + 1)
    }

    // MARK: Steps

    private var steps: some View {
        HStack(spacing: 10) {
            step(1, .shareStepKey, done: add.step != .key, current: add.step == .key)
            line(done: add.step != .key)
            step(2, .shareStepFingerprint, done: add.step == .working, current: add.step == .fingerprint)
            line(done: add.step == .working)
            step(3, .shareStepEncrypt, done: false, current: add.step == .working)
        }
    }

    private func step(_ number: Int, _ label: LocalizedStringResource, done: Bool, current: Bool) -> some View {
        HStack(spacing: 8) {
            ZStack {
                Rectangle().fill(current ? Color.inverse : Color.clear)
                if done {
                    Icon(.Icons.check, size: 12).foregroundStyle(Color.ink)
                } else {
                    Text(verbatim: "\(number)")
                        .font(Theme.mono(11, weight: .semibold))
                        .foregroundStyle(current ? Color.onInverse : Color.secondaryInk)
                }
            }
            .frame(width: 20, height: 20)
            .border(current ? Color.clear : done ? Color.ink : Color.hairline, width: 1)
            SystemLabel(label, color: done || current ? .ink : .secondaryInk)
        }
    }

    private func line(done: Bool) -> some View {
        Rectangle().fill(done ? Color.ink : Color.hairline).frame(width: 40, height: 1)
    }

    // MARK: 1. The key

    private var keyStep: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text(.shareAddKeyDetail)
                .font(Theme.sans(14))
                .foregroundStyle(Color.ink)
                .fixedSize(horizontal: false, vertical: true)
            Text(verbatim: "gpg --armor --export camille@exemple.fr > camille.asc")
                .font(Theme.mono(12, weight: .regular))
                .foregroundStyle(Color.secondaryInk)
                .textSelection(.enabled)
                .padding(.horizontal, 12)
                .padding(.vertical, 8)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(Color.surface)
                .border(Color.hairline, width: 1)
            HStack(spacing: 10) {
                ActionButton(title: .shareAddChooseFile, key: "⌘O", icon: .Icons.importFile) { model.chooseKeyFile() }
                ActionButton(title: .shareAddPaste, kind: .secondary, key: "⌘V") { add.readClipboard() }
            }
            .disabled(add.isReading)
        }
    }

    // MARK: 2. The fingerprint

    private var fingerprintStep: some View {
        VStack(alignment: .leading, spacing: 18) {
            if let key = add.key {
                HStack(spacing: 14) {
                    Avatar(name: add.name, size: 40)
                    VStack(alignment: .leading, spacing: 3) {
                        Text(verbatim: add.name).font(Theme.sans(16, weight: .semibold)).foregroundStyle(Color.ink)
                        if !add.email.isEmpty {
                            Text(verbatim: add.email).font(Theme.sans(13)).foregroundStyle(Color.secondaryInk)
                        }
                    }
                    Spacer(minLength: 12)
                    VStack(alignment: .trailing, spacing: 3) {
                        SystemLabel(.shareAddFrom(source: add.source))
                        SystemLabel(
                            verbatim: [key.algorithm.isEmpty ? nil : key.algorithm, Formats.expiry(of: key)]
                                .compactMap(\.self).joined(separator: " · "))
                    }
                }
                .padding(.horizontal, 16)
                .padding(.vertical, 12)
                .background(Color.surface)
                .border(Color.hairline, width: 1)

                VStack(alignment: .leading, spacing: 8) {
                    SystemLabel(.shareFingerprintLabel(count: key.fingerprint.count))
                    ForEach(Fingerprint.lines(key.fingerprint), id: \.self) { line in
                        Text(verbatim: line)
                            .font(Theme.mono(30, weight: .medium))
                            .foregroundStyle(Color.ink)
                            .textSelection(.enabled)
                    }
                }
                .padding(.horizontal, 20)
                .padding(.vertical, 16)
                .frame(maxWidth: .infinity, alignment: .leading)
                .border(Color.ink, width: 1)

                if add.isAlreadyThere {
                    Banner(.shareAddAlreadyThere(name: add.firstName))
                } else {
                    Text(.shareAddCallThem(name: add.firstName, count: key.fingerprint.count))
                        .font(Theme.sans(14))
                        .foregroundStyle(Color.ink)
                        .fixedSize(horizontal: false, vertical: true)
                    Checkbox(isOn: $add.hasRead, label: .shareAddHasRead(count: key.fingerprint.count))
                        .disabled(add.step == .working)
                    HStack(alignment: .firstTextBaseline, spacing: 10) {
                        SystemLabel(.shareThen)
                        Text(verbatim: then)
                            .font(Theme.sans(13))
                            .foregroundStyle(Color.secondaryInk)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                }
            }
        }
    }

    /// "6 entries of clients/ encrypted again for 3 keys, one commit, sent to Ada."
    private var then: String {
        if add.isMissingKey { return String(localized: .shareAddLearnThen) }
        let count = add.entryCount
        let keys = add.people.count + 1
        let others = add.others
        if others.isEmpty || model.vault.syncBadge == .localOnly {
            return String(localized: .shareAddThen(count: count, folder: add.folder + "/", keys: keys))
        }
        return String(
            localized: .shareAddThenSent(
                count: count, folder: add.folder + "/", keys: keys, names: ListFormatter.localizedString(byJoining: others)))
    }
}

/// `⌘⌫` on a person. Nobody is led to believe that taking a key off takes
/// back what was read: the banner says it first, then the passwords to
/// change, already ticked. Same rule as deleting: `⌘⌫` confirms, `↵` does
/// nothing.
struct RemovePersonSheet: View {
    let model: ManagerModel
    let remove: RemovePersonModel

    var body: some View {
        SheetFrame(
            kicker: .shareRemoveKicker(folder: remove.folder),
            title: Text(.shareRemoveTitle(name: remove.firstName, folder: remove.folder + "/")), width: 760
        ) {
            HStack(spacing: 12) {
                Icon(.Icons.warn, size: 16).foregroundStyle(Color.ink)
                Text(.shareRemoveKeeps(name: remove.firstName))
                    .font(Theme.sans(14, weight: .medium))
                    .foregroundStyle(Color.ink)
                Spacer(minLength: 0)
            }
            .padding(.horizontal, 16)
            .padding(.vertical, 12)
            .background(Color.surface)
            .overlay(alignment: .leading) { Rectangle().fill(Color.danger).frame(width: 3) }

            Text(.shareRemoveDetail(count: remove.entries.count))
                .font(Theme.sans(14.5))
                .foregroundStyle(Color.ink)
                .fixedSize(horizontal: false, vertical: true)

            if !remove.entries.isEmpty {
                VStack(alignment: .leading, spacing: 12) {
                    SystemLabel(.shareRemoveToChange(count: remove.checked.count))
                    LazyVGrid(columns: [GridItem(.flexible(), alignment: .topLeading), GridItem(.flexible(), alignment: .topLeading)], spacing: 12) {
                        ForEach(Array(remove.entries.enumerated()), id: \.element.path) { index, entry in
                            entryCheck(entry, focused: index == remove.focus) {
                                remove.setFocus(index)
                                remove.toggle(entry.path)
                            }
                        }
                    }
                }
                .padding(.horizontal, 18)
                .padding(.vertical, 14)
                .background(Color.surface)
                .border(Color.hairline, width: 1)
                Text(.shareRemoveHealth)
                    .font(Theme.sans(13))
                    .foregroundStyle(Color.secondaryInk)
                    .fixedSize(horizontal: false, vertical: true)
            }
            if !remove.accounts.isEmpty {
                VStack(alignment: .leading, spacing: 10) {
                    SystemLabel(.spaceRemoveAccounts)
                    ForEach(remove.accounts, id: \.self) { login in
                        Checkbox(
                            isOn: Binding { remove.accountsToRemove.contains(login) } set: { _ in remove.toggleAccount(login) },
                            label: .spaceRemoveAccount(login: login))
                    }
                }
            }
            if let failure = remove.failure {
                Banner(failure)
            }
        } info: {
            Text(.shareRemoveEnterNever)
                .font(Theme.sans(12.5))
                .foregroundStyle(Color.secondaryInk)
        } buttons: {
            ActionButton(title: .editCancel, kind: .secondary, key: "ESC") { model.closeSheet() }
                .disabled(remove.isWorking)
            ActionButton(
                title: remove.checked.isEmpty ? .shareRemoveConfirmPlain : .shareRemoveConfirm(count: remove.checked.count),
                kind: .danger, key: "⌘⌫"
            ) { model.confirmRemovePerson() }
            .disabled(remove.isWorking)
        }
    }

    private func entryCheck(_ entry: Entry, focused: Bool, toggle: @escaping () -> Void) -> some View {
        let isOn = remove.checked.contains(entry.path)
        return Button(action: toggle) {
            HStack(alignment: .top, spacing: 10) {
                ZStack {
                    Rectangle().fill(isOn ? Color.inverse : Color.clear)
                    if isOn { Icon(.Icons.check, size: 12).foregroundStyle(Color.onInverse) }
                }
                .frame(width: 16, height: 16)
                .border(Color.ink, width: 1)
                .padding(.top, 2)
                VStack(alignment: .leading, spacing: 2) {
                    Text(verbatim: entry.name).font(Theme.sans(14, weight: .medium)).foregroundStyle(Color.ink)
                    if let website = remove.websites[entry.path] {
                        Text(verbatim: website).font(Theme.sans(12.5)).foregroundStyle(Color.secondaryInk)
                    }
                }
                Spacer(minLength: 0)
            }
            .padding(4)
            .overlay { if focused { Rectangle().strokeBorder(Color.highlight, lineWidth: 1) } }
            .contentShape(Rectangle())
        }
        .buttonStyle(PressedStyle())
        .accessibilityAddTraits(isOn ? .isSelected : [])
    }
}
