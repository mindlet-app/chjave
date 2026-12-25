import ChjaveCore
import ChjaveKit
import Observation
import SwiftUI

/// The password of a form, new entry or edited one: typed, pasted, or
/// generated with `⌘G`. A generated one is shown in clear, to be checked;
/// a typed one is masked until revealed.
@MainActor
@Observable
final class PasswordDraft {
    var text: String
    var isRevealed: Bool
    /// The recipe of the generator is unfolded under the field.
    var showsRecipe = false
    /// The last password drawn, kept for its exact count of bits.
    private var generated: GeneratedPassword?

    init(text: String = "", isRevealed: Bool = false) {
        self.text = text
        self.isRevealed = isRevealed
    }

    /// True while the field holds what the generator gave.
    var isGenerated: Bool { !text.isEmpty && generated?.password == text }

    func generate(with settings: GeneratorSettings) {
        let password = settings.make()
        generated = password
        text = password.password
        isRevealed = true
    }

    /// Exact for a generated password; only an estimate for a typed one.
    var strength: PasswordStrength {
        if isGenerated, let generated {
            return PasswordStrength(entropyBits: generated.entropyBits, strength: generated.strength)
        }
        return estimateStrength(password: text)
    }
}

/// The password field of both forms, in the same place and the same shape:
/// a wide field with its reveal and generate actions, how strong it is, and
/// the recipe of the generator, folded away.
struct PasswordInput<ID: Hashable>: View {
    let label: LocalizedStringResource
    @Bindable var draft: PasswordDraft
    @Bindable var settings: GeneratorSettings
    var prompt: String = ""
    var error: LocalizedStringResource?
    /// A secret for developers is pasted: how strong it is says nothing.
    var showsStrength = true
    /// Said at the end of the line: the password differs from the saved one.
    var isChanged = false
    let id: ID
    var focus: FocusState<ID?>.Binding

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Field(
                label: label, text: $draft.text, prompt: prompt, mono: draft.isRevealed, isSecret: !draft.isRevealed,
                error: error, id: id, focus: focus
            ) {
                HStack(spacing: 16) {
                    RowAction(
                        label: draft.isRevealed ? .detailHide : .detailReveal, key: "⌘R",
                        icon: draft.isRevealed ? .Icons.eyeoff : .Icons.eye
                    ) { draft.isRevealed.toggle() }
                    RowAction(label: .editGenerate, key: "⌘G", icon: .Icons.bolt) { draft.generate(with: settings) }
                }
            }
            // On one line, or on two when the column is narrow.
            ViewThatFits(in: .horizontal) {
                HStack(spacing: 12) {
                    strength
                    Spacer(minLength: 8)
                    if isChanged { SystemLabel(.editChanged, color: .ink) }
                    recipeToggle
                }
                VStack(alignment: .leading, spacing: 8) {
                    HStack(spacing: 12) {
                        strength
                        Spacer(minLength: 8)
                        if isChanged { SystemLabel(.editChanged, color: .ink) }
                    }
                    recipeToggle
                }
            }
            if draft.showsRecipe {
                GeneratorRecipeView(settings: settings)
            }
        }
        // A new recipe gives a new password, unless the person typed theirs.
        .onChange(of: settings.recipe) { if draft.isGenerated { draft.generate(with: settings) } }
    }

    @ViewBuilder
    private var strength: some View {
        if showsStrength, !draft.text.isEmpty {
            StrengthMeter(strength: draft.strength.strength, bits: draft.strength.entropyBits)
        }
    }

    private var recipeToggle: some View {
        Button {
            draft.showsRecipe.toggle()
        } label: {
            HStack(spacing: 6) {
                Icon(.Icons.sliders, size: 12)
                SystemLabel(verbatim: settings.summary)
                Icon(draft.showsRecipe ? .Icons.up : .Icons.down, size: 10)
            }
            .foregroundStyle(Color.secondaryInk)
            .contentShape(Rectangle())
        }
        .buttonStyle(PressedStyle())
        .help(Text(.generatorRecipeHelp))
        .accessibilityLabel(Text(.generatorRecipe))
        .accessibilityValue(Text(verbatim: settings.summary))
    }
}

/// The recipe of the generator, unfolded: random or PIN, the length, and
/// the kinds of characters. Kept for the next password, and the next launch.
struct GeneratorRecipeView: View {
    @Bindable var settings: GeneratorSettings

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack(spacing: 16) {
                Segmented(options: [(.random, .generatorRandom), (.pin, .generatorPin)], selection: $settings.kind)
                    .frame(width: 220)
                SystemLabel(.generatorLength)
                LineSlider(value: $settings.length, range: settings.lengthRange, label: .generatorLength)
                Text(verbatim: "\(settings.length)")
                    .font(Theme.mono(13))
                    .monospacedDigit()
                    .foregroundStyle(Color.ink)
                    .frame(width: 20, alignment: .trailing)
                KeyCap(key: "⌘− ⌘+", color: .secondaryInk)
            }
            if settings.kind == .random {
                // Each box as wide as its words: the examples follow them.
                HStack(spacing: 28) {
                    Checkbox(isOn: $settings.digits, label: .generatorDigits, hint: "0-9").fixedSize()
                    Checkbox(isOn: $settings.symbols, label: .generatorSymbols, hint: "!@#-").fixedSize()
                    Checkbox(isOn: $settings.avoidLookalikes, label: .generatorLookalikes, hint: "0 O l 1").fixedSize()
                    Spacer(minLength: 0)
                }
            }
        }
        .padding(14)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Color.surface)
        .border(Color.hairline, width: 1)
    }
}
