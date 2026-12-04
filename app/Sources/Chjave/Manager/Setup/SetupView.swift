import ChjaveCore
import SwiftUI

/// The first launch: the four steps on the left, the current one on the
/// right. Every screen has one main action, on `↵`.
struct SetupView: View {
    @Bindable var model: SetupModel

    var body: some View {
        HStack(spacing: 0) {
            SetupRail(model: model)
            Rectangle().fill(Color.hairline).frame(width: 1)
            VStack(spacing: 0) {
                ScrollView {
                    VStack(alignment: .leading, spacing: 28) {
                        head
                        VStack(alignment: .leading, spacing: 12) {
                            switch model.step {
                            case .store: StoreStep(model: model)
                            case .key: KeyStep(model: model)
                            case .backup: BackupStep(model: model)
                            case .mac: MacStep(model: model)
                            }
                            if let failure = model.failure { Banner(failure) }
                        }
                    }
                    .padding(.horizontal, 56)
                    .padding(.top, 48)
                    .padding(.bottom, 24)
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
                .scrollIndicators(.never)
                .scrollBounceBehavior(.basedOnSize)
                Rule()
                foot
            }
        }
    }

    private var head: some View {
        VStack(alignment: .leading, spacing: 8) {
            SystemLabel(kicker)
            Text(title)
                .font(Theme.sans(30, weight: .semibold))
                .kerning(-0.45)
                .foregroundStyle(Color.ink)
                .fixedSize(horizontal: false, vertical: true)
            Text(text)
                .font(Theme.sans(15))
                .foregroundStyle(Color.secondaryInk)
                .lineSpacing(5)
                .frame(maxWidth: 640, alignment: .leading)
                .fixedSize(horizontal: false, vertical: true)
        }
    }

    private var foot: some View {
        HStack(spacing: 10) {
            if model.step != .store {
                ActionButton(title: .setupBack, kind: .ghost, key: "⌘←") { model.back() }
            }
            if model.step == .store && model.storeChoices.count > 1 || model.step == .key {
                KeyHint(key: "↑↓", action: .footerChoose).padding(.leading, model.step == .store ? 0 : 12)
            }
            Spacer(minLength: 10)
            if model.isWorking { SystemLabel(.setupWorking, color: .ink).padding(.trailing, 6) }
            if model.step == .backup {
                ActionButton(title: .setupLater, kind: .ghost, key: "⌘→") { model.postponeBackup() }
            }
            ActionButton(title: action, key: "↵") { model.advance() }
                .disabled(!model.canAdvance)
        }
        .padding(.horizontal, 56)
        .padding(.vertical, 14)
        .background(Color.surface)
    }

    private var storeExists: Bool { model.hasStore }

    private var kicker: LocalizedStringResource {
        switch model.step {
        case .store: .setupStoreKicker
        case .key, .backup: .setupKeyKicker
        case .mac: .setupMacKicker
        }
    }

    private var title: LocalizedStringResource {
        switch model.step {
        case .store: storeExists ? .setupStoreFoundTitle : .setupStoreMissingTitle
        case .key: storeExists ? .setupKeyTitle : .setupKeyTitleNew
        case .backup: .setupBackupTitle
        case .mac: .setupMacTitle
        }
    }

    private var text: LocalizedStringResource {
        switch model.step {
        case .store: storeExists ? .setupStoreFoundText : .setupStoreMissingText(path: Formats.tilde(model.storePath))
        case .key: .setupKeyText
        case .backup: .setupBackupText
        case .mac: .setupMacText
        }
    }

    /// What `↵` does, in the words of the choice that is selected.
    private var action: LocalizedStringResource {
        switch model.step {
        case .store: storeExists ? .setupStoreUseButton : .setupContinue
        case .key:
            switch model.keyChoice {
            case .create: .setupKeyCreateButton
            case .importBackup: .setupKeyImportButton
            default: .setupContinue
            }
        case .backup: .setupContinue
        case .mac: .setupMacFinish
        }
    }
}

/// The left column of the first launch: where you are among the four steps,
/// and what the finished ones settled.
private struct SetupRail: View {
    let model: SetupModel

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: 10) {
                Mark(size: 14)
                Text(verbatim: "Chjave").font(Theme.sans(15, weight: .semibold)).foregroundStyle(Color.ink)
            }
            .padding(.horizontal, 24)
            .padding(.top, 24)
            .padding(.bottom, 8)
            SystemLabel(.setupProgress(step: model.step.rawValue + 1))
                .padding(.horizontal, 24)
                .padding(.bottom, 16)
            Rule()
            ForEach(SetupModel.Step.allCases, id: \.self) { step in row(step) }
            Spacer(minLength: 0)
            Text(.setupResume)
                .font(Theme.sans(12))
                .foregroundStyle(Color.secondaryInk)
                .lineSpacing(2)
                .fixedSize(horizontal: false, vertical: true)
                .padding(.horizontal, 24)
                .padding(.top, 16)
                .padding(.bottom, 20)
        }
        .frame(width: 300, alignment: .leading)
        .frame(maxHeight: .infinity)
        .background(Color.surface)
    }

    private func row(_ step: SetupModel.Step) -> some View {
        let isOn = step == model.step
        let isDone = step.rawValue < model.step.rawValue
        return HStack(alignment: .top, spacing: 12) {
            ZStack {
                if isDone {
                    Icon(.Icons.check, size: 12).foregroundStyle(Color.ink)
                } else {
                    Text(verbatim: "\(step.rawValue + 1)")
                        .font(Theme.mono(10, weight: .semibold))
                        .foregroundStyle(isOn ? Color.onHighlight : Color.secondaryInk)
                }
            }
            .frame(width: 20, height: 20)
            .border(isDone ? Color.ink : isOn ? Color.onHighlight : Color.tertiaryInk, width: 1)
            VStack(alignment: .leading, spacing: 2) {
                Text(name(step))
                    .font(Theme.sans(14, weight: isOn || isDone ? .semibold : .regular))
                    .foregroundStyle(isOn ? Color.onHighlight : isDone ? Color.ink : Color.secondaryInk)
                    .frame(height: 20)
                if isDone, let result = result(step) {
                    // A long path keeps its end: the folder name, the count.
                    SystemLabel(verbatim: result).truncationMode(.head)
                }
            }
        }
        .padding(.leading, 24)
        .padding(.trailing, 16)
        .padding(.vertical, 12)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(isOn ? Color.highlight : Color.clear)
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(isOn ? .isSelected : [])
    }

    private func name(_ step: SetupModel.Step) -> LocalizedStringResource {
        switch step {
        case .store: .setupStepStore
        case .key: .setupStepKey
        case .backup: .setupStepBackup
        case .mac: .setupStepMac
        }
    }

    /// What a finished step settled, in a few words.
    private func result(_ step: SetupModel.Step) -> String? {
        switch step {
        case .store:
            guard model.hasStore, let health = model.health else { return String(localized: .setupResultNewStore) }
            return Formats.tilde(model.storePath) + " · " + String(localized: .listCount(count: Int(health.entryCount)))
        case .key: return model.chosenKey.map { Formats.fingerprint($0.fingerprint) }
        case .backup:
            guard let date = model.exportedAt else { return String(localized: .setupResultLater) }
            return String(localized: .setupResultExported(day: Formats.shortDay(date)))
        case .mac: return nil
        }
    }
}

/// One choice among several. The chosen one has a thick ink border and a
/// filled square.
private struct OptionCard<Extra: View>: View {
    let isOn: Bool
    let title: String
    var text: LocalizedStringResource?
    var verbatim: String?
    var tag: LocalizedStringResource?
    var isDisabled = false
    let pick: () -> Void
    @ViewBuilder var extra: () -> Extra

    var body: some View {
        HStack(alignment: .top, spacing: 14) {
            ZStack {
                Rectangle().fill(isOn ? Color.inverse : Color.clear)
                if isOn { Rectangle().fill(Color.onInverse).frame(width: 8, height: 8) }
            }
            .frame(width: 16, height: 16)
            .border(isDisabled ? Color.tertiaryInk : Color.ink, width: 1)
            .padding(.top, 2)
            VStack(alignment: .leading, spacing: 4) {
                HStack(spacing: 10) {
                    Text(verbatim: title)
                        .font(Theme.sans(14.5, weight: .semibold))
                        .foregroundStyle(isDisabled ? Color.secondaryInk : Color.ink)
                        .lineLimit(1)
                    if let tag { Tag(text: tag, color: .ink) }
                }
                .frame(minHeight: 20)
                if let text { detail(Text(text)) }
                if let verbatim { detail(Text(verbatim: verbatim)) }
                extra()
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 14)
        .background(isOn ? Color.paper : Color.clear)
        .border(isOn ? Color.ink : Color.hairline, width: isOn ? 2 : 1)
        .contentShape(Rectangle())
        .onTapGesture { if !isDisabled { pick() } }
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(isOn ? [.isButton, .isSelected] : .isButton)
    }

    private func detail(_ text: Text) -> some View {
        text.font(Theme.sans(13))
            .foregroundStyle(Color.secondaryInk)
            .lineSpacing(3)
            .fixedSize(horizontal: false, vertical: true)
    }
}

extension OptionCard where Extra == EmptyView {
    init(
        isOn: Bool, title: String, text: LocalizedStringResource? = nil, verbatim: String? = nil,
        tag: LocalizedStringResource? = nil, isDisabled: Bool = false, pick: @escaping () -> Void
    ) {
        self.init(
            isOn: isOn, title: title, text: text, verbatim: verbatim, tag: tag, isDisabled: isDisabled, pick: pick,
            extra: { EmptyView() })
    }
}

// MARK: 1. The store

private struct StoreStep: View {
    @Bindable var model: SetupModel
    @FocusState private var focus: Input?

    private enum Input: Hashable {
        case address
    }

    var body: some View {
        if model.hasStore, let health = model.health {
            OptionCard(isOn: true, title: String(localized: .setupStoreUse), pick: { model.storeChoice = .found }) {
                VStack(alignment: .leading, spacing: 6) {
                    Found(title: Formats.tilde(model.storePath), detail: names(health))
                    if let key = health.usableKeys.first {
                        Found(
                            title: String(localized: .setupStoreFoundKey(name: Formats.name(of: key.userId))),
                            detail: Formats.fingerprint(key.fingerprint) + " · " + expiry(key))
                    } else {
                        Found(title: String(localized: .setupStoreFoundNoKey), detail: nil, isMissing: true)
                    }
                    if let remote = health.sync.remoteUrl {
                        Found(title: String(localized: .setupStoreFoundRemote), detail: Formats.remote(remote))
                    } else if health.sync.isRepository {
                        Found(title: String(localized: .setupStoreFoundLocal), detail: String(localized: .syncLocalOnly))
                    } else {
                        Found(title: String(localized: .setupStoreFoundNoGit), detail: nil, isMissing: true)
                    }
                }
                .padding(.top, 6)
            }
        } else {
            OptionCard(
                isOn: model.storeChoice == .create, title: String(localized: .setupStoreCreate),
                text: .setupStoreCreateText, pick: { model.storeChoice = .create })
            OptionCard(
                isOn: model.storeChoice == .clone, title: String(localized: .setupStoreClone),
                text: .setupStoreCloneText,
                pick: { model.storeChoice = .clone }
            ) {
                if model.storeChoice == .clone {
                    Field(
                        .setupStoreCloneAddress, text: $model.cloneAddress, prompt: "git@example.com:me/store.git",
                        mono: true, id: Input.address, focus: $focus
                    )
                    .padding(.top, 8)
                }
            }
        }
        Banner(.setupStoreNames)
            // The address takes the keyboard as soon as its option is chosen, by the arrows as by a click.
            // One turn later: the field is not in the window yet when the choice changes.
            .task(id: model.storeChoice) { focus = model.storeChoice == .clone ? .address : nil }
    }

    private func names(_ health: Health) -> String {
        let entries = String(localized: .listCount(count: Int(health.entryCount)))
        let folders = model.folderCount
        return folders > 0 ? entries + " · " + String(localized: .setupStoreFolders(count: folders)) : entries
    }
}

/// A fact found on the machine: a check, what it is, a detail in the
/// system voice. A hollow square when it is missing.
private struct Found: View {
    let title: String
    let detail: String?
    var isMissing = false

    var body: some View {
        HStack(spacing: 8) {
            if isMissing {
                Rectangle().fill(Color.clear).frame(width: 8, height: 8).border(Color.ink, width: 1).frame(width: 14)
            } else {
                Icon(.Icons.check, size: 14).foregroundStyle(Color.ink)
            }
            Text(verbatim: title).font(Theme.sans(13.5)).foregroundStyle(Color.ink).lineLimit(1)
            if let detail { SystemLabel(verbatim: detail).truncationMode(.middle) }
        }
    }
}

/// "no expiry", or the day the key stops being valid.
private func expiry(_ key: KeyInfo) -> String {
    key.expires.map { String(localized: .setupKeyExpires(day: Formats.day($0))) } ?? String(localized: .setupKeyNoExpiry)
}

// MARK: 2. The key

private struct KeyStep: View {
    @Bindable var model: SetupModel
    @FocusState private var focus: Input?

    private enum Input: Hashable {
        case name, email
    }

    var body: some View {
        ForEach(model.keyOptions) { option in
            OptionCard(
                isOn: model.keyChoice == .existing(option.key.fingerprint), title: Formats.name(of: option.key.userId),
                verbatim: describe(option), tag: option.opensStore ? .setupKeyOfStore : nil,
                isDisabled: !option.isSelectable, pick: { model.keyChoice = .existing(option.key.fingerprint) })
        }
        if model.canCreateKey {
            OptionCard(
                isOn: model.keyChoice == .create, title: String(localized: .setupKeyCreate), text: .setupKeyCreateText,
                pick: { model.keyChoice = .create }
            ) {
                if model.keyChoice == .create {
                    HStack(alignment: .top, spacing: 12) {
                        Field(.setupKeyName, text: $model.keyName, id: Input.name, focus: $focus)
                        Field(.setupKeyEmail, text: $model.keyEmail, id: Input.email, focus: $focus)
                    }
                    .padding(.top, 8)
                }
            }
        }
        OptionCard(
            isOn: model.keyChoice == .importBackup, title: String(localized: .setupKeyImport), text: .setupKeyImportText,
            pick: { model.keyChoice = .importBackup }
        )
        // The name takes the keyboard as soon as "create" is chosen, one turn later: its field is not there yet.
        .task(id: model.keyChoice) { focus = model.keyChoice == .create ? .name : nil }
    }

    /// "ada@example.com · A828 3691 723D CDD4 · created 14 March 2025 · no expiry".
    private func describe(_ option: SetupModel.KeyOption) -> String {
        let key = option.key
        var parts = [Formats.email(of: key.userId), Formats.fingerprint(key.fingerprint)].compactMap(\.self)
        if let created = key.created { parts.append(String(localized: .setupKeyCreated(day: Formats.day(created)))) }
        parts.append(expiry(key))
        let line = parts.joined(separator: " · ")
        return option.isSelectable ? line : line + ". " + String(localized: .setupKeyWrong)
    }
}

// MARK: 3. The backup

private struct BackupStep: View {
    @Bindable var model: SetupModel

    var body: some View {
        HStack(alignment: .top, spacing: 14) {
            Icon(.Icons.exportFile, size: 20).foregroundStyle(Color.ink)
            VStack(alignment: .leading, spacing: 4) {
                Text(.setupBackupFileTitle).font(Theme.sans(14.5, weight: .semibold)).foregroundStyle(Color.ink)
                Text(.setupBackupFileText)
                    .font(Theme.sans(13))
                    .foregroundStyle(Color.secondaryInk)
                    .lineSpacing(3)
                    .fixedSize(horizontal: false, vertical: true)
                if let date = model.exportedAt {
                    HStack(spacing: 6) {
                        Icon(.Icons.check, size: 12).foregroundStyle(Color.ink)
                        SystemLabel(.setupBackupExported(when: Formats.moment(date)), color: .ink)
                    }
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            ActionButton(title: .setupBackupExport, kind: .secondary, size: .small, key: "⌘E") { model.chooseExportFile() }
                .disabled(model.chosenKey == nil || model.isWorking)
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 14)
        .border(Color.hairline, width: 1)

        Checkbox(isOn: $model.passphraseNoted, label: .setupBackupNoted).padding(.top, 6)
        Banner(.setupBackupWarning, kind: .warning)
    }
}

// MARK: 4. The Mac

private struct MacStep: View {
    let model: SetupModel

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack(spacing: 24) {
                VStack(alignment: .leading, spacing: 4) {
                    SystemLabel(.setupMacHotkeyLabel)
                    Text(.setupMacHotkeyTitle).font(Theme.sans(16, weight: .semibold)).foregroundStyle(Color.ink)
                    Text(.setupMacHotkeyText)
                        .font(Theme.sans(13))
                        .foregroundStyle(Color.secondaryInk)
                        .lineSpacing(3)
                        .fixedSize(horizontal: false, vertical: true)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                HStack(spacing: 8) {
                    BigKey(text: "⌥")
                    Text(verbatim: "+").font(Theme.sans(15)).foregroundStyle(Color.secondaryInk)
                    BigKey(text: String(localized: .keySpace).uppercased())
                }
                .accessibilityElement()
                .accessibilityLabel(Text(verbatim: "⌥ " + String(localized: .keySpace)))
            }
            Rule()
            HStack(spacing: 8) {
                if model.hotKeyIsFree {
                    Icon(.Icons.check, size: 14).foregroundStyle(Color.ink)
                    Text(.setupMacHotkeyFree).font(Theme.sans(13)).foregroundStyle(Color.ink)
                } else {
                    Icon(.Icons.warn, size: 14).foregroundStyle(Color.danger)
                    Text(.setupMacHotkeyTaken).font(Theme.sans(13)).foregroundStyle(Color.ink)
                }
                Spacer(minLength: 16)
                Checkbox(
                    isOn: Binding(get: { model.launchesAtLogin }, set: { model.setLaunchesAtLogin($0) }),
                    label: .setupMacLogin)
            }
        }
        .padding(.horizontal, 18)
        .padding(.top, 16)
        .padding(.bottom, 14)
        .background(Color.surface)
        .border(Color.hairline, width: 1)
    }
}

/// A key drawn large, to show a shortcut rather than hint at it.
private struct BigKey: View {
    let text: String

    var body: some View {
        Text(verbatim: text)
            .font(Theme.mono(15))
            .foregroundStyle(Color.ink)
            .padding(.horizontal, 14)
            .padding(.vertical, 10)
            .background(Color.paper)
            .border(Color.ink, width: 1)
    }
}
