import ChjaveAssistant
import ChjaveCore
import ChjaveKit
import SwiftUI

/// The sheet for a new entry: the fields of an entry being edited, in the
/// same order and the same shapes, so that nothing has to be looked for
/// twice. An account or a secret for developers, `⌃⇥` from one to the other.
struct NewEntrySheet: View {
    let model: ManagerModel
    @Bindable var new: NewEntryModel
    @FocusState private var focus: Input?
    /// The caret of the name field.
    @State private var caret: TextSelection?

    typealias Input = NewEntryModel.Input

    var body: some View {
        SheetFrame(kicker: .newKicker, title: Text(.newTitle), width: 680, focused: focus) {
            HStack(spacing: 10) {
                Segmented(options: [(.account, .newKindAccount), (.dev, .newKindDev)], selection: $new.kind)
                    .frame(width: 300)
                KeyCap(key: "⌃⇥", color: .secondaryInk)
                    .help(Text(.newKindSwitch))
                Spacer(minLength: 0)
            }
            if new.canDescribe { describe.id(Input.describe) }
            name.id(Input.path)
            switch new.kind {
            case .account:
                HStack(alignment: .top, spacing: 12) {
                    Field(.detailUsername, text: $new.draft.username, id: Input.username, focus: $focus).id(Input.username)
                    Field(.detailUrl, text: $new.draft.url, prompt: "https://…", id: Input.url, focus: $focus).id(Input.url)
                }
            case .dev:
                VStack(alignment: .leading, spacing: 8) {
                    HStack(alignment: .top, spacing: 12) {
                        Field(
                            .newEnv, text: $new.draft.env, prompt: variableFor(path: new.trimmedPath), mono: true,
                            error: new.draft.envIsInvalid ? .newEnvInvalid : nil, id: Input.env, focus: $focus
                        )
                        .id(Input.env)
                        Field(
                            .newExpires, text: $new.draft.expires, prompt: "2027-03-01", mono: true,
                            error: new.draft.expiresIsInvalid ? .newExpiresInvalid : nil,
                            help: new.draft.expiresIsInvalid ? nil : .newExpiresHelp, id: Input.expires, focus: $focus
                        )
                        .id(Input.expires)
                    }
                    if !new.draft.envIsInvalid, !new.trimmedPath.hasSuffix("/"), !new.trimmedPath.isEmpty {
                        Text(.newEnvHelp(line: Formats.reference(variable: new.variable, path: new.trimmedPath)))
                            .font(Theme.sans(12))
                            .foregroundStyle(Color.secondaryInk)
                            .lineSpacing(2)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                }
            }
            PasswordInput(
                label: new.kind == .dev ? .detailValue : .detailPassword, draft: new.password,
                settings: model.services.generator,
                prompt: String(localized: new.kind == .dev ? .newValuePrompt : .newPasswordPrompt),
                showsStrength: new.kind == .account, id: Input.password, focus: $focus
            )
            .id(Input.password)
            if new.kind == .account {
                TwoFactorField(
                    label: .newOtp, text: $new.draft.otp, address: new.otpAddress, problem: new.qrProblem,
                    id: Input.otp, focus: $focus, paste: { model.pasteQr() },
                    drop: { image in Task { await new.readQr(image) } }
                )
                .id(Input.otp)
            }
            // `↵` goes to the next line here; `⌘↵` still creates the entry.
            TextArea(label: .detailNotes, text: $new.draft.notes, lines: 3, id: Input.notes, focus: $focus).id(Input.notes)
            if let failure = new.saving.failure { Banner(failure) }
        } info: {
            if !new.readers.isEmpty {
                HStack(spacing: 8) {
                    SystemLabel(.detailReaders)
                    HStack(spacing: 4) {
                        ForEach(new.readers, id: \.fingerprint) { reader in
                            Avatar(name: reader.userId, solid: isOwn(reader))
                                .help(reader.userId.isEmpty ? reader.fingerprint : reader.userId)
                        }
                    }
                }
            }
        } buttons: {
            ActionButton(title: .editCancel, kind: .secondary, key: "ESC") { model.closeSheet() }
            ActionButton(
                title: new.trimmedPath.isEmpty ? .newCreateEmpty : .newCreate(path: new.trimmedPath), key: "⌘↵"
            ) { model.create() }
            .disabled(!new.canCreate || new.saving.isRunning)
        }
        .onAppear {
            if new.focus == .describe { focus = .describe } else { focusName() }
        }
        // The model decides the order of the fields; a click is told back.
        .onChange(of: new.focus) { focus = new.focus }
        .onChange(of: focus) { new.focus = focus }
        // A suggestion or a folder lands in the name: the caret goes after it.
        .onChange(of: new.suggestion) { if new.suggestion != nil { focusName() } }
        .onChange(of: new.completionCount) { focusName() }
        // The folder decides who can read: look again when it changes.
        .task(id: new.folder) { await model.loadReaders(for: new) }
    }

    /// The name, and under it the folders that fit what is typed: `⇥`
    /// takes the first, a click any of them.
    private var name: some View {
        VStack(alignment: .leading, spacing: 8) {
            Field(
                .newName, text: $new.path, prompt: String(localized: .newNamePrompt), mono: true, selection: $caret,
                id: Input.path, focus: $focus)
            let completions = focus == .path ? new.completions : []
            if !completions.isEmpty {
                HStack(spacing: 6) {
                    KeyCap(key: "⇥", color: .secondaryInk)
                    ForEach(Array(completions.enumerated()), id: \.element) { index, folder in
                        chip(folder, isFirst: index == 0)
                    }
                    Spacer(minLength: 0)
                }
                .accessibilityElement(children: .contain)
                .accessibilityLabel(Text(.newFolders))
            } else if new.isNewFolder {
                SystemLabel(.newFolderNew(folder: new.folder))
            }
            Text(new.kind == .dev ? .newNameHelpDev : .newNameHelp)
                .font(Theme.sans(12))
                .foregroundStyle(Color.secondaryInk)
                .lineSpacing(2)
                .fixedSize(horizontal: false, vertical: true)
        }
    }

    /// The account in a sentence, for the assistant: `↵` asks it. What it
    /// answers fills the fields on the left, to check before creating.
    private var describe: some View {
        let provider = model.services.assistant.provider.name
        return VStack(alignment: .leading, spacing: 10) {
            Field(
                label: .newDescribe, text: $new.description, prompt: String(localized: .newDescribePrompt),
                help: new.suggestion == nil && new.suggestionFailure == nil ? .newDescribeHelp(provider: provider) : nil,
                lines: 1...3, id: Input.describe, focus: $focus
            ) {
                if new.isSuggesting {
                    ProgressView().controlSize(.small).accessibilityLabel(Text(.newDescribeWorking(provider: provider)))
                } else {
                    Button { model.suggest() } label: { KeyCap(key: "↵").contentShape(Rectangle()) }
                        .buttonStyle(PressedStyle())
                        .disabled(!new.canSuggest)
                        .accessibilityLabel(Text(.newDescribeSuggest))
                }
            }
            if let failure = new.suggestionFailure {
                Banner(failure)
            } else if let suggestion = new.suggestion {
                Banner(text: said(suggestion), kind: suggestion.exists || !suggestion.similar.isEmpty ? .warning : .info)
            }
        }
        .padding(16)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Color.surface)
        .border(Color.hairline, width: 1)
    }

    /// Why there, then what to look at: a name already taken, an account
    /// that may already be in the store.
    private func said(_ suggestion: FilingSuggestion) -> Text {
        var text = Text(verbatim: suggestion.reason)
        if suggestion.exists {
            text = text + Text(verbatim: " ") + Text(.newSuggestionExists(path: suggestion.path)).fontWeight(.semibold)
        }
        if !suggestion.similar.isEmpty {
            let paths = suggestion.similar.formatted(.list(type: .and))
            text = text + Text(verbatim: " ") + Text(.newSuggestionSimilar(paths: paths)).fontWeight(.semibold)
        }
        return text + Text(verbatim: " ") + Text(.newSuggestionCheck)
    }

    /// A folder offered for the name. The first is filled: `⇥` takes it.
    private func chip(_ folder: String, isFirst: Bool) -> some View {
        Button {
            new.complete(with: folder)
        } label: {
            Text(verbatim: folder + " /")
                .font(Theme.mono(11))
                .textCase(.uppercase)
                .kerning(0.6)
                .lineLimit(1)
                .foregroundStyle(isFirst ? Color.onInverse : Color.ink)
                .padding(.horizontal, 6)
                .padding(.vertical, 3)
                .background(isFirst ? Color.inverse : Color.clear)
                .border(Color.ink, width: 1)
                .contentShape(Rectangle())
        }
        .buttonStyle(PressedStyle())
    }

    /// Puts the keyboard in the name, after the folder. macOS selects the
    /// whole text of a field focused by code: one key would erase the folder.
    private func focusName() {
        new.focus = .path
        focus = .path
        Task {
            // Once now, and once macOS has selected everything: the sheet
            // scrolls, and its field gets the keyboard a moment later.
            caret = TextSelection(insertionPoint: new.path.endIndex)
            try? await Task.sleep(for: .milliseconds(60))
            guard focus == .path else { return }
            caret = nil
            caret = TextSelection(insertionPoint: new.path.endIndex)
        }
    }

    private func isOwn(_ reader: KeyInfo) -> Bool {
        model.setup.health?.secretKeys.contains { $0.fingerprint == reader.fingerprint } ?? false
    }
}
