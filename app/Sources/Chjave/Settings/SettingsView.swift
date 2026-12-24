import ChjaveAssistant
import ChjaveCore
import ChjaveNotices
import SwiftUI

/// The Settings window: the sections on the left, one line per setting on
/// the right. Each line says what it does or protects, then its control.
///
/// Only what really works is here. A choice is written to `SettingsModel`
/// at once: there is no "apply" button.
struct SettingsView: View {
    let model: SettingsWindowModel

    var body: some View {
        HStack(spacing: 0) {
            sidebar
            Rectangle().fill(Color.hairline).frame(width: 1)
            VStack(spacing: 0) {
                head
                Rule(strong: true)
                ScrollView {
                    VStack(spacing: 0) { content }
                        .padding(.horizontal, 28)
                        .padding(.top, 6)
                        .padding(.bottom, 24)
                }
                .scrollIndicators(.never)
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
            .background(Color.paper)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
    }

    // MARK: The sections

    private var sidebar: some View {
        VStack(spacing: 0) {
            HStack(spacing: 8) {
                Mark()
                Text(.settingsWindowTitle).font(Theme.sans(13, weight: .semibold)).foregroundStyle(Color.ink)
                Spacer(minLength: 4)
            }
            .padding(.leading, 16)
            .padding(.trailing, 12)
            .frame(height: 48)
            Rule()
            VStack(spacing: 0) {
                ForEach(SettingsWindowModel.Section.allCases, id: \.self) { section in
                    SidebarRow(
                        icon: section.icon, title: Text(section.shortTitle), key: "⌘\(section.rawValue + 1)",
                        isOn: model.section == section
                    ) { model.section = section }
                }
            }
            .padding(.top, 8)
            Spacer(minLength: 0)
        }
        .frame(width: SidebarView.width)
        .frame(maxHeight: .infinity)
        .background(Color.surface)
    }

    private var head: some View {
        HStack(alignment: .bottom, spacing: 8) {
            VStack(alignment: .leading, spacing: 2) {
                SystemLabel(.settingsKicker)
                Text(model.section.title)
                    .font(Theme.sans(24, weight: .semibold))
                    .kerning(-0.24)
                    .foregroundStyle(Color.ink)
                    .frame(height: 30)
            }
            Spacer(minLength: 12)
            KeyHint(key: "ESC", action: .settingsClose)
        }
        .padding(.horizontal, 28)
        .padding(.top, 18)
        .padding(.bottom, 16)
    }

    @ViewBuilder
    private var content: some View {
        switch model.section {
        case .general: GeneralSection(model: model)
        case .security: SecuritySection(settings: model.settings)
        case .sync: SyncSection(model: model)
        case .keys: KeysSection(model: model)
        case .assistant: AssistantSection(assistant: model.services.assistant)
        case .tools: ToolsSection(tools: model.services.tools)
        case .about: AboutSection(model: model)
        }
    }
}

extension SettingsWindowModel.Section {
    var title: LocalizedStringResource {
        switch self {
        case .general: .settingsGeneral
        case .security: .settingsSecurity
        case .sync: .settingsSync
        case .keys: .settingsKeys
        case .assistant: .settingsAssistant
        case .tools: .settingsTools
        case .about: .settingsAbout
        }
    }

    /// For the sidebar, which is narrow.
    var shortTitle: LocalizedStringResource {
        self == .tools ? .settingsToolsShort : title
    }

    var icon: ImageResource {
        switch self {
        case .general: .Icons.sliders
        case .security: .Icons.lock
        case .sync: .Icons.sync
        case .keys: .Icons.key
        case .assistant: .Icons.bolt
        case .tools: .Icons.terminal
        case .about: .Icons.info
        }
    }
}

// MARK: - One line

/// A setting: its name and one sentence on the left, its control on the
/// right, a hairline under it.
struct SettingRow<Control: View>: View {
    let title: LocalizedStringResource
    var detail: Text?
    var isLast = false
    @ViewBuilder var control: () -> Control

    var body: some View {
        VStack(spacing: 0) {
            HStack(alignment: .center, spacing: 24) {
                VStack(alignment: .leading, spacing: 2) {
                    Text(title)
                        .font(Theme.sans(14, weight: .medium))
                        .foregroundStyle(Color.ink)
                    if let detail {
                        detail
                            .font(Theme.sans(12.5))
                            .foregroundStyle(Color.secondaryInk)
                            .lineSpacing(2)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                control()
            }
            .padding(.vertical, 13)
            if !isLast { Rule() }
        }
    }
}

extension SettingRow where Control == EmptyView {
    /// A line that only says something.
    init(title: LocalizedStringResource, detail: Text?, isLast: Bool = false) {
        self.init(title: title, detail: detail, isLast: isLast) { EmptyView() }
    }
}

/// A value in the mono face, as the system writes it.
struct Value: View {
    let text: String
    var quiet = false

    var body: some View {
        Text(verbatim: text)
            .font(Theme.mono(12.5, weight: .regular))
            .foregroundStyle(quiet ? Color.secondaryInk : Color.ink)
            .lineLimit(1)
            .truncationMode(.middle)
            .textSelection(.enabled)
    }
}

extension LocalizedStringResource {
    /// A name that is the same in every language: a provider, a browser.
    static func verbatim(_ name: String) -> LocalizedStringResource {
        LocalizedStringResource(String.LocalizationValue(stringLiteral: name))
    }
}

/// "45 s", "10 min", "1 h": the short form, for the choices of a line.
private func short(_ seconds: TimeInterval) -> LocalizedStringResource {
    let value = Int(seconds)
    if value % 3600 == 0 { return .settingsHours(count: value / 3600) }
    if value % 60 == 0 { return .settingsMinutes(count: value / 60) }
    return .settingsSeconds(count: value)
}

private func choices(_ values: [TimeInterval]) -> [(value: TimeInterval, label: LocalizedStringResource)] {
    values.map { ($0, short($0)) }
}

// MARK: - General

private struct GeneralSection: View {
    let model: SettingsWindowModel

    private var settings: SettingsModel { model.settings }
    private var loginItem: LoginItem { model.services.loginItem }
    private var hotKey: HotKeyModel { model.services.hotKey }

    var body: some View {
        @Bindable var settings = settings
        SettingRow(title: .settingsLoginTitle, detail: Text(loginDetail)) {
            HStack(spacing: 12) {
                if loginItem.state == .needsApproval {
                    ActionButton(title: .settingsLoginApprove, kind: .secondary, size: .small) {
                        loginItem.openSystemSettings()
                    }
                }
                Switch(
                    isOn: Binding(get: { loginItem.state != .off }, set: { loginItem.set($0) }),
                    label: .settingsLoginTitle)
            }
        }
        if let failure = loginItem.failure {
            Banner(failure).padding(.vertical, 10)
        }
        NoticeRow(model: model, topic: .changes, title: .settingsNoticeChangesTitle, detail: .settingsNoticeChangesDetail)
        NoticeRow(model: model, topic: .expiry, title: .settingsNoticeExpiryTitle, detail: .settingsNoticeExpiryDetail)
        SettingRow(title: .settingsAppearanceTitle, detail: Text(.settingsAppearanceDetail)) {
            Segmented(
                options: [(.system, .settingsAppearanceSystem), (.light, .settingsAppearanceLight), (.dark, .settingsAppearanceDark)],
                selection: $settings.appearance
            )
            .fixedSize()
        }
        SettingRow(title: .settingsAccentTitle, detail: Text(.settingsAccentDetail)) {
            AccentPicker(selection: $settings.accent)
        }
        SettingRow(title: .settingsShortcutTitle, detail: shortcutDetail, isLast: true) {
            ShortcutRecorder(model: model)
        }
    }

    private var loginDetail: LocalizedStringResource {
        switch loginItem.state {
        case .needsApproval: .settingsLoginNeedsApproval
        case .on, .off: .settingsLoginDetail
        }
    }

    /// What the shortcut does, or why it does nothing: the refusal of the
    /// last try first, since it is the freshest news.
    private var shortcutDetail: Text {
        if let refusal = model.refusal {
            let sentence: LocalizedStringResource =
                switch refusal {
                case .needsModifier: .settingsShortcutNeedsModifier
                case .usedByChjave(let label): .settingsShortcutUsedByChjave(shortcut: label)
                case .taken(let label): .settingsShortcutTaken(shortcut: label)
                }
            return Text(sentence).foregroundStyle(Color.danger)
        }
        if model.isRecording { return Text(.settingsShortcutRecording) }
        if !hotKey.isFree { return Text(.settingsShortcutNotFree(shortcut: hotKey.current.label)).foregroundStyle(Color.danger) }
        return Text(.settingsShortcutDetail)
    }
}

/// A subject of the notices, on or off. macOS is asked for permission when
/// one is turned on, and if it refuses the line says where to change that.
private struct NoticeRow: View {
    let model: SettingsWindowModel
    let topic: Topic
    let title: LocalizedStringResource
    let detail: LocalizedStringResource

    private var notices: Notices { model.services.notices }

    var body: some View {
        SettingRow(title: title, detail: Text(notices.isBlocked ? .settingsNoticeBlocked : detail)) {
            HStack(spacing: 12) {
                if notices.isBlocked {
                    ActionButton(title: .settingsLoginApprove, kind: .secondary, size: .small) {
                        model.openNoticeSettings()
                    }
                }
                Switch(
                    isOn: Binding(
                        get: { notices.isOn(topic) }, set: { wanted in Task { await notices.set(topic, on: wanted) } }),
                    label: title)
            }
        }
    }
}

/// The global shortcut, drawn as its keys. A click listens for a new one;
/// the window hands it the next key press (see `SettingsWindowModel.record`).
private struct ShortcutRecorder: View {
    let model: SettingsWindowModel

    var body: some View {
        HStack(spacing: 12) {
            Button {
                model.toggleRecording()
            } label: {
                HStack(spacing: 4) {
                    if model.isRecording {
                        Text(.settingsShortcutPress)
                            .font(Theme.mono(11))
                            .textCase(.uppercase)
                            .foregroundStyle(Color.onHighlight)
                    } else {
                        ForEach(Array(model.services.hotKey.current.keys.enumerated()), id: \.offset) { _, key in
                            KeyCap(key: key.uppercased())
                        }
                    }
                }
                .padding(.horizontal, 10)
                .frame(minWidth: 120, minHeight: 28)
                .background(model.isRecording ? Color.highlight : Color.clear)
                .border(model.isRecording ? Color.highlight : Color.ink, width: 1)
                .contentShape(Rectangle())
            }
            .buttonStyle(PressedStyle())
            .accessibilityLabel(Text(.settingsShortcutTitle))
            .accessibilityValue(Text(verbatim: model.services.hotKey.current.label))
            ActionButton(
                title: model.isRecording ? .settingsShortcutCancel : .settingsShortcutChange, kind: .ghost, size: .small
            ) { model.toggleRecording() }
        }
    }
}

// MARK: - Security

private struct SecuritySection: View {
    let settings: SettingsModel

    var body: some View {
        @Bindable var settings = settings
        SettingRow(title: .settingsIdleTitle, detail: Text(.settingsIdleDetail)) {
            Segmented(options: choices(SettingsModel.idleLimits), selection: $settings.idleLimit).fixedSize()
        }
        SettingRow(title: .settingsSleepTitle, detail: Text(.settingsSleepDetail)) {
            Switch(isOn: $settings.locksOnSleep, label: .settingsSleepTitle)
        }
        SettingRow(title: .settingsClipboardTitle, detail: Text(.settingsClipboardDetail)) {
            Segmented(options: choices(SettingsModel.clipboardLifetimes), selection: $settings.clipboardLifetime).fixedSize()
        }
        SettingRow(title: .settingsRevealTitle, detail: Text(.settingsRevealDetail)) {
            Segmented(options: choices(SettingsModel.revealLifetimes), selection: $settings.revealLifetime).fixedSize()
        }
        // Said here because one looks for it here: the passphrase is not Chjave's to keep.
        SettingRow(title: .settingsPassphraseTitle, detail: Text(.settingsPassphraseDetail), isLast: true)
    }
}

// MARK: - Sync

private struct SyncSection: View {
    let model: SettingsWindowModel

    private var vault: VaultModel { model.vault }
    private var status: SyncStatus? { vault.syncStatus }

    var body: some View {
        if let status, status.isRepository, let remote = status.remoteUrl {
            SettingRow(title: .settingsSyncRemote, detail: Text(.settingsSyncRemoteDetail)) {
                Value(text: Formats.remote(remote)).frame(maxWidth: 320, alignment: .trailing)
            }
            SettingRow(title: .settingsSyncBranch, detail: nil) {
                Value(text: status.branch ?? String(localized: .syncViewNone))
            }
            SettingRow(title: .settingsSyncLast, detail: Text(.settingsSyncLastDetail), isLast: true) {
                HStack(spacing: 12) {
                    Value(text: lastExchange, quiet: true)
                    ActionButton(title: .menuSync, kind: .secondary, size: .small, key: "⌘S") { model.synchronize() }
                        .disabled(vault.syncBadge == .syncing)
                }
            }
        } else {
            let isRepository = status?.isRepository == true
            SettingRow(
                title: isRepository ? .errorNoRemoteTitle : .journalNoGitTitle,
                detail: Text(isRepository ? .errorNoRemoteDetail : .journalNoGitDetail), isLast: true)
        }
    }

    /// Git notes the last time it reached the remote.
    private var lastExchange: String {
        guard let seconds = status?.lastSync else { return String(localized: .settingsSyncNever) }
        return Formats.moment(Date(timeIntervalSince1970: TimeInterval(seconds)))
    }
}

// MARK: - Keys

private struct KeysSection: View {
    let model: SettingsWindowModel

    private var setup: SetupModel { model.setup }

    var body: some View {
        if let key = setup.backupKey {
            SettingRow(title: .settingsKeyInUse, detail: Text(verbatim: Formats.key(key))) {
                Value(text: Formats.name(of: key.userId))
            }
        } else {
            SettingRow(title: .settingsKeyInUse, detail: Text(.settingsKeyNone)) { EmptyView() }
        }
        SettingRow(title: .settingsReaders, detail: Text(.settingsReadersDetail(count: model.readers.count))) {
            VStack(alignment: .trailing, spacing: 4) {
                ForEach(model.readers, id: \.fingerprint) { reader in
                    HStack(spacing: 8) {
                        Text(verbatim: Formats.name(of: reader.userId))
                            .font(Theme.sans(13))
                            .foregroundStyle(Color.ink)
                            .lineLimit(1)
                        Value(text: String(Formats.fingerprint(reader.fingerprint).suffix(9)), quiet: true)
                    }
                }
            }
        }
        SettingRow(title: .settingsPublicKeyTitle, detail: Text(.settingsPublicKeyDetail)) {
            ActionButton(title: .settingsPublicKeySave, kind: .secondary, size: .small, icon: .Icons.exportFile) {
                model.savePublicKey()
            }
            .disabled(setup.backupKey == nil)
        }
        SettingRow(title: .settingsBackupTitle, detail: Text(backupDetail), isLast: model.backupFailure == nil) {
            ActionButton(title: .settingsBackupSave, kind: .secondary, size: .small, icon: .Icons.exportFile) {
                model.saveBackup()
            }
            .disabled(setup.backupKey == nil || model.isSavingBackup)
        }
        if let failure = model.backupFailure {
            Banner(failure).padding(.vertical, 10)
        }
    }

    private var backupDetail: LocalizedStringResource {
        setup.exportedAt.map { .settingsBackupDone(day: $0.formatted(date: .long, time: .omitted)) } ?? .settingsBackupNever
    }
}

// MARK: - Assistant

/// The assistant that files a new entry from a sentence: who runs it, its
/// key, and what may leave the Mac. Each line says what it sends.
private struct AssistantSection: View {
    let assistant: AssistantModel

    @State private var key = ""
    @State private var failure: Failure?
    @FocusState private var focus: Input?

    enum Input: Hashable { case key }

    private var provider: String { assistant.provider.name }

    var body: some View {
        @Bindable var assistant = assistant
        SettingRow(title: .settingsAssistantProviderTitle, detail: Text(.settingsAssistantProviderDetail)) {
            Segmented(
                options: assistant.providers.map { ($0.id, .verbatim($0.name)) },
                selection: Binding(get: { assistant.provider.id }, set: { assistant.choose(provider: $0) })
            )
            .fixedSize()
        }
        SettingRow(title: .settingsAssistantModelTitle, detail: Text(.settingsAssistantModelDetail)) {
            Segmented(
                options: assistant.provider.models.map { ($0.id, .verbatim($0.name)) },
                selection: Binding(get: { assistant.model.id }, set: { assistant.choose(model: $0) })
            )
            .fixedSize()
        }
        SettingRow(title: .settingsAssistantKeyTitle, detail: Text(keyDetail)) {
            if assistant.hasKey {
                HStack(spacing: 12) {
                    Value(text: "••••••••", quiet: true)
                    ActionButton(title: .settingsAssistantKeyForget, kind: .danger, size: .small) { forget() }
                }
            } else {
                HStack(spacing: 8) {
                    SecureField(
                        text: $key,
                        prompt: Text(.settingsAssistantKeyPrompt).foregroundStyle(Color.tertiaryInk)
                    ) { Text(.settingsAssistantKeyTitle) }
                    .textFieldStyle(.plain)
                    .font(Theme.mono(12.5, weight: .regular))
                    .foregroundStyle(Color.ink)
                    .focused($focus, equals: .key)
                    .onSubmit { save() }
                    .padding(.horizontal, 10)
                    .frame(width: 200, height: 28)
                    .background(focus == .key ? Color.paper : Color.surface)
                    .border(focus == .key ? Color.ink : Color.hairline, width: focus == .key ? 2 : 1)
                    ActionButton(title: .settingsAssistantKeySave, kind: .secondary, size: .small) { save() }
                        .disabled(key.trimmingCharacters(in: .whitespaces).isEmpty)
                }
            }
        }
        if let failure {
            Banner(failure).padding(.vertical, 10)
        }
        SettingRow(title: .settingsAssistantSharingTitle(provider: provider), detail: Text(sharingDetail)) {
            Segmented(
                options: [
                    (.sentence, .settingsAssistantSharingSentence), (.folders, .settingsAssistantSharingFolders),
                    (.names, .settingsAssistantSharingNames),
                ],
                selection: $assistant.sharing
            )
            .fixedSize()
        }
        SettingRow(title: .settingsAssistantNeverTitle, detail: Text(.settingsAssistantNeverDetail), isLast: true)
    }

    private var keyDetail: LocalizedStringResource {
        assistant.hasKey
            ? .settingsAssistantKeySaved(provider: provider) : .settingsAssistantKeyMissing(provider: provider)
    }

    private var sharingDetail: LocalizedStringResource {
        switch assistant.sharing {
        case .sentence: .settingsAssistantSharingSentenceDetail
        case .folders: .settingsAssistantSharingFoldersDetail
        case .names: .settingsAssistantSharingNamesDetail
        }
    }

    private func save() {
        do {
            try assistant.saveKey(key)
            key = ""
            failure = nil
        } catch {
            failure = Failure(error)
        }
    }

    private func forget() {
        do {
            try assistant.forgetKey()
            failure = nil
        } catch {
            failure = Failure(error)
        }
    }
}

// MARK: - About

/// Where Chjave stands with its updates, and the two choices Sparkle offers.
private struct UpdateRows: View {
    let updates: UpdateModel

    var body: some View {
        @Bindable var updates = updates
        SettingRow(title: .settingsUpdates, detail: Text(status)) {
            if updates.isWorking {
                ActionButton(title: actionTitle, kind: actionKind, size: .small) { updates.act() }
                    .disabled(!updates.canCheck && updates.state == .idle)
            }
        }
        SettingRow(title: .settingsUpdatesAuto, detail: Text(.settingsUpdatesAutoDetail)) {
            Switch(isOn: $updates.checksAutomatically, label: .settingsUpdatesAuto)
                .disabled(!updates.isWorking)
        }
        SettingRow(title: .settingsUpdatesInstallAuto, detail: Text(.settingsUpdatesInstallAutoDetail)) {
            Switch(isOn: $updates.installsAutomatically, label: .settingsUpdatesInstallAuto)
                .disabled(!updates.isWorking || !updates.checksAutomatically)
        }
    }

    private var status: LocalizedStringResource {
        guard updates.isEnabled else { return .settingsUpdatesOff }
        guard updates.isWorking else { return .settingsUpdatesBroken }
        switch updates.state {
        case .available(let version): return .settingsUpdatesAvailable(version: version)
        case .ready(let version): return .settingsUpdatesReady(version: version)
        case .idle:
            guard let last = updates.lastCheck else { return .settingsUpdatesNever }
            return .settingsUpdatesChecked(when: EntryRow.ago(UInt64(last.timeIntervalSince1970)))
        }
    }

    private var actionTitle: LocalizedStringResource {
        switch updates.state {
        case .idle: .settingsUpdatesCheck
        case .available: .settingsUpdatesInstall
        case .ready: .settingsUpdatesRestart
        }
    }

    private var actionKind: ButtonKind {
        updates.state == .idle ? .secondary : .primary
    }
}

private struct AboutSection: View {
    let model: SettingsWindowModel

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 14) {
                Mark(size: 40)
                VStack(alignment: .leading, spacing: 0) {
                    Text(verbatim: "Chjave").font(Theme.sans(22, weight: .semibold)).foregroundStyle(Color.ink)
                    Value(text: String(localized: .settingsAboutVersion(app: model.appVersion, core: coreVersion())), quiet: true)
                }
                Spacer(minLength: 0)
            }
            .padding(.vertical, 14)
            Rule()
        }
        UpdateRows(updates: model.services.updates)
        SettingRow(title: .settingsAboutPublisher, detail: Text(.settingsAboutCopyright)) {
            Value(text: "SAS Mindlet")
        }
        SettingRow(title: .settingsAboutSource, detail: nil) {
            HStack(spacing: 12) {
                Value(text: (SettingsWindowModel.sourceAddress.host() ?? "") + SettingsWindowModel.sourceAddress.path())
                ActionButton(title: .settingsAboutOpen, kind: .secondary, size: .small, key: "⌘O", icon: .Icons.ext) {
                    model.openSource()
                }
            }
            // The address and the button keep their full width: the title gives way.
            .fixedSize()
        }
        SettingRow(title: .settingsAboutCodeLicence, detail: Text(.settingsAboutCodeLicenceDetail)) {
            ActionButton(title: .settingsAboutLicence, kind: .ghost, size: .small) { model.openCodeLicence() }
        }
        SettingRow(title: .settingsAboutFormat, detail: Text(.settingsAboutFormatDetail))
        SettingRow(title: .settingsAboutTools, detail: nil) {
            Value(text: tools, quiet: true)
        }
        SettingRow(title: .settingsAboutFonts, detail: Text(.settingsAboutFontsDetail)) {
            ActionButton(title: .settingsAboutLicence, kind: .ghost, size: .small) { model.openFontLicence() }
        }
        SettingRow(title: .settingsAboutUpdater, detail: Text(.settingsAboutUpdaterDetail)) {
            ActionButton(title: .settingsAboutLicence, kind: .ghost, size: .small) { model.openUpdaterLicence() }
        }
        SettingRow(title: .settingsAboutPrivacy, detail: Text(.settingsAboutPrivacyDetail), isLast: true)
    }

    /// "GnuPG 2.4.7 · Git 2.47.1", or what is missing.
    private var tools: String {
        let health = model.setup.health
        let gpg = health?.gpgVersion.map { "GnuPG " + $0 } ?? String(localized: .settingsAboutMissing(tool: "GnuPG"))
        let git = health?.gitVersion.map { "Git " + $0 } ?? String(localized: .settingsAboutMissing(tool: "Git"))
        return gpg + " · " + git
    }
}

/// The accents, each a square of its colour, the chosen one framed. `←→`
/// move the choice when it has the focus.
private struct AccentPicker: View {
    @Binding var selection: Accent

    var body: some View {
        HStack(spacing: 8) {
            ForEach(Accent.allCases, id: \.self) { accent in
                Button { selection = accent } label: {
                    VStack(spacing: 6) {
                        ZStack {
                            Rectangle().fill(accent.color("Highlight"))
                            Text(verbatim: "Aa")
                                .font(Theme.sans(12, weight: .semibold))
                                .foregroundStyle(accent.color("OnHighlight"))
                        }
                        .frame(width: 34, height: 26)
                        .padding(3)
                        .overlay { Rectangle().strokeBorder(selection == accent ? Color.ink : Color.hairline, lineWidth: 1) }
                        Text(name(of: accent))
                            .font(Theme.sans(11.5, weight: selection == accent ? .semibold : .regular))
                            .foregroundStyle(selection == accent ? Color.ink : Color.secondaryInk)
                    }
                    .contentShape(Rectangle())
                }
                .buttonStyle(PressedStyle())
                .accessibilityLabel(Text(name(of: accent)))
                .accessibilityAddTraits(selection == accent ? .isSelected : [])
            }
        }
        .focusable()
        .focusEffectDisabled()
        .onKeyPress(.leftArrow) { step(-1) }
        .onKeyPress(.rightArrow) { step(1) }
    }

    private func step(_ offset: Int) -> KeyPress.Result {
        let all = Accent.allCases
        guard let index = all.firstIndex(of: selection) else { return .ignored }
        selection = all[min(max(index + offset, 0), all.count - 1)]
        return .handled
    }

    private func name(of accent: Accent) -> LocalizedStringResource {
        switch accent {
        case .violet: .settingsAccentViolet
        case .blue: .settingsAccentBlue
        case .green: .settingsAccentGreen
        case .graphite: .settingsAccentGraphite
        }
    }
}
