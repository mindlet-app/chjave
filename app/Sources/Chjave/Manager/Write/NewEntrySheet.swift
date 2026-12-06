import ChjaveAssistant
import ChjaveCore
import SwiftUI

/// The sheet for a new entry. On the left what the person types, on the
/// right what Chjave offers: a password, already generated, and under it a
/// place for the entry, if an assistant is set up.
struct NewEntrySheet: View {
    let model: ManagerModel
    @Bindable var new: NewEntryModel
    @FocusState private var focus: Input?
    /// The caret of the name field.
    @State private var caret: TextSelection?

    typealias Input = NewEntryModel.Input

    var body: some View {
        SheetFrame(kicker: .newKicker, title: Text(.newTitle), width: 820) {
            HStack(alignment: .top, spacing: 24) {
                left
                VStack(spacing: 16) {
                    GeneratorView(
                        generator: new.generator, focus: $focus, label: new.kind == .dev ? .generatorValue : nil)
                    if new.canDescribe { describe }
                }
            }
            if let failure = new.failure { Banner(failure) }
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
            .disabled(!new.canCreate || new.isSaving)
        }
        .onAppear {
            if new.focus == .describe { focus = .describe } else { focusName() }
        }
        // The model decides the order of the fields; a click is told back.
        .onChange(of: new.focus) { focus = new.focus }
        .onChange(of: focus) { new.focus = focus }
        // A suggestion lands in the name: the caret goes after it, not over it.
        .onChange(of: new.suggestion) { if new.suggestion != nil { focusName() } }
        // The folder decides who can read: look again when it changes.
        .task(id: new.folder) { await model.loadReaders(for: new) }
    }

    private var left: some View {
        VStack(alignment: .leading, spacing: 12) {
            Segmented(options: [(.account, .newKindAccount), (.dev, .newKindDev)], selection: $new.kind)
                .padding(.bottom, 4)
            Field(
                .newName, text: $new.path, prompt: String(localized: .newNamePrompt), mono: true, selection: $caret,
                id: Input.path, focus: $focus)
            if !new.folders.isEmpty {
                // Wraps to more lines when there are many folders.
                ViewThatFits(in: .horizontal) {
                    HStack(spacing: 6) { chips(limit: nil) }
                    HStack(spacing: 6) { chips(limit: 3) }
                }
            }
            Text(new.kind == .dev ? .newNameHelpDev : .newNameHelp)
                .font(Theme.sans(12))
                .foregroundStyle(Color.secondaryInk)
                .lineSpacing(2)
                .fixedSize(horizontal: false, vertical: true)
                .padding(.bottom, 2)
            switch new.kind {
            case .account:
                Field(.detailUsername, text: $new.username, id: Input.username, focus: $focus)
                Field(.detailUrl, text: $new.url, prompt: "https://…", id: Input.url, focus: $focus)
                TwoFactorField(
                    label: .newOtp, text: $new.otpUri, address: new.otpAddress, problem: new.qrProblem,
                    id: Input.otp, focus: $focus, paste: { model.pasteQr() },
                    drop: { image in Task { await new.readQr(image) } })
            case .dev:
                HStack(alignment: .top, spacing: 12) {
                    Field(
                        .newEnv, text: $new.env, prompt: variableFor(path: new.trimmedPath), mono: true,
                        error: new.envIsInvalid ? .newEnvInvalid : nil, id: Input.env, focus: $focus)
                    Field(
                        .newExpires, text: $new.expires, prompt: "2027-03-01", mono: true,
                        error: new.expiresIsInvalid ? .newExpiresInvalid : nil,
                        help: new.expiresIsInvalid ? nil : .newExpiresHelp, id: Input.expires, focus: $focus)
                    .frame(width: 168)
                }
                if !new.envIsInvalid, !new.trimmedPath.hasSuffix("/"), !new.trimmedPath.isEmpty {
                    Text(.newEnvHelp(line: Formats.reference(variable: new.variable, path: new.trimmedPath)))
                        .font(Theme.sans(12))
                        .foregroundStyle(Color.secondaryInk)
                        .lineSpacing(2)
                        .fixedSize(horizontal: false, vertical: true)
                }
            }
            // `↵` goes to the next line here; `⌘↵` still creates the entry.
            TextArea(label: .detailNotes, text: $new.notes, lines: 3, id: Input.notes, focus: $focus)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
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
        .frame(width: GeneratorView.width)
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

    /// The folders that exist, one click each. The chosen one is filled.
    @ViewBuilder
    private func chips(limit: Int?) -> some View {
        SystemLabel(.newFolders)
        ForEach(limit.map { Array(new.folders.prefix($0)) } ?? new.folders, id: \.self) { folder in
            let isOn = new.folder == folder
            Button {
                new.place(in: folder)
                focusName()
            } label: {
                Text(verbatim: folder + " /")
                    .font(Theme.mono(10))
                    .textCase(.uppercase)
                    .kerning(0.6)
                    .lineLimit(1)
                    .foregroundStyle(isOn ? Color.onInverse : Color.ink)
                    .padding(.horizontal, 6)
                    .padding(.vertical, 2)
                    .background(isOn ? Color.inverse : Color.clear)
                    .border(Color.ink, width: 1)
                    .contentShape(Rectangle())
            }
            .buttonStyle(PressedStyle())
            .accessibilityAddTraits(isOn ? .isSelected : [])
        }
    }

    /// Puts the keyboard in the name, after the folder. macOS selects the
    /// whole text of a field focused by code: one key would erase the folder.
    private func focusName() {
        new.focus = .path
        focus = .path
        Task { caret = TextSelection(insertionPoint: new.path.endIndex) }
    }

    private func isOwn(_ reader: KeyInfo) -> Bool {
        model.setup.health?.secretKeys.contains { $0.fingerprint == reader.fingerprint } ?? false
    }
}

/// The password generator: the password, how strong it is, and the recipe.
struct GeneratorView: View {
    /// The width of the right column of the sheet.
    static let width: CGFloat = 332

    @Bindable var generator: GeneratorModel
    var focus: FocusState<NewEntryModel.Input?>.Binding
    /// Said above the password in place of "generated" or "typed".
    var label: LocalizedStringResource?

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            SystemLabel(label ?? (generator.isGenerated ? .generatorGenerated : .generatorTyped))
            HStack(spacing: 8) {
                // It can be typed over: the account may already exist.
                TextField(text: Binding(get: { generator.password }, set: { generator.type($0) })) {
                    Text(.detailPassword)
                }
                .textFieldStyle(.plain)
                .font(Theme.mono(15))
                .foregroundStyle(Color.ink)
                .tint(Color.ink)
                .autocorrectionDisabled()
                .focused(focus, equals: .password)
                .frame(height: 22)
                RowAction(label: .generatorAnother, key: "⌘G") { generator.regenerate() }
            }
            .padding(.leading, 12)
            .padding(.trailing, 10)
            .padding(.vertical, 10)
            .background(Color.paper)
            .border(Color.ink, width: focus.wrappedValue == .password ? 2 : 1)

            StrengthMeter(strength: generator.strength, bits: generator.entropyBits)
            Text(sentence)
                .font(Theme.sans(12))
                .foregroundStyle(Color.secondaryInk)
                .lineSpacing(2)
                .fixedSize(horizontal: false, vertical: true)
                .frame(minHeight: 34, alignment: .top)
                .padding(.bottom, 2)

            Segmented(options: [(.random, .generatorRandom), (.pin, .generatorPin)], selection: $generator.kind)
            HStack(spacing: 10) {
                SystemLabel(.generatorLength)
                LineSlider(value: $generator.length, range: generator.lengthRange, label: .generatorLength)
                Text(verbatim: "\(generator.length)")
                    .font(Theme.mono(13))
                    .monospacedDigit()
                    .foregroundStyle(Color.ink)
                    .frame(width: 20, alignment: .trailing)
                KeyCap(key: "⌘− ⌘+", color: .secondaryInk)
            }
            if generator.kind == .random {
                Checkbox(isOn: $generator.digits, label: .generatorDigits, hint: "0-9")
                Checkbox(isOn: $generator.symbols, label: .generatorSymbols, hint: "!@#-")
                Checkbox(isOn: $generator.avoidLookalikes, label: .generatorLookalikes, hint: "0 O l 1")
            }
        }
        .padding(16)
        .frame(width: Self.width)
        .background(Color.surface)
        .border(Color.hairline, width: 1)
    }

    /// The strength in plain words. Exact for a generated password; a typed
    /// one only gets an estimate, and says so.
    private var sentence: LocalizedStringResource {
        guard generator.isGenerated else { return .strengthTypedDetail }
        return switch generator.strength {
        case .weak: .strengthWeakDetail
        case .fair: .strengthFairDetail
        case .strong: .strengthStrongDetail
        case .veryStrong: .strengthVeryStrongDetail
        }
    }
}
