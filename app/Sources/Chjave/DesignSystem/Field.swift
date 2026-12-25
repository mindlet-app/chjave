import SwiftUI

/// A text field of the kit: its label above, a bordered box, and under it
/// an error or a short fact. What explains the field goes behind its "i".
///
/// At rest the box sits on the surface colour with a hairline. With the
/// keyboard in it, it takes the paper colour and a 2 point ink border: you
/// always see where you type.
///
/// `ID` is the form's own list of fields. The form holds one `@FocusState`
/// and hands it to each field, so it can move the keyboard from code.
struct Field<ID: Hashable, Trailing: View>: View {
    let label: LocalizedStringResource
    @Binding var text: String
    var prompt: String = ""
    /// Fixed-width letters: for a path, a password shown in clear.
    var mono = false
    /// Draws dots instead of the text.
    var isSecret = false
    var error: LocalizedStringResource?
    var help: LocalizedStringResource?
    var info: LocalizedStringResource?
    /// For a sentence: the field grows from the first number of lines to
    /// the second as the text wraps. Nil keeps it to one line that scrolls.
    var lines: ClosedRange<Int>?
    /// Where the caret is. Only a form that has to move it passes one.
    var selection: Binding<TextSelection?>?
    let id: ID
    var focus: FocusState<ID?>.Binding
    @ViewBuilder var trailing: () -> Trailing

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 6) {
                SystemLabel(label)
                if let info { InfoButton(info) }
            }
            HStack(spacing: 8) {
                input
                    .textFieldStyle(.plain)
                    .font(mono ? Theme.mono(14, weight: .regular) : Theme.sans(14))
                    .foregroundStyle(Color.ink)
                    .tint(Color.ink)
                    .autocorrectionDisabled()
                    .focused(focus, equals: id)
                    .frame(minHeight: 20)
                    .fixedSize(horizontal: false, vertical: lines != nil)
                trailing()
            }
            .padding(.horizontal, 12)
            .padding(.vertical, 9)
            .background(isFocused ? Color.paper : Color.surface)
            .border(error != nil ? Color.danger : isFocused ? Color.ink : Color.hairline, width: isFocused ? 2 : 1)
            .contentShape(Rectangle())
            .onTapGesture { focus.wrappedValue = id }
            if let error {
                Text(error).font(Theme.sans(12)).foregroundStyle(Color.danger).fixedSize(horizontal: false, vertical: true)
            }
            if let help {
                Text(help)
                    .font(Theme.sans(12))
                    .foregroundStyle(Color.secondaryInk)
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private var isFocused: Bool { focus.wrappedValue == id }

    @ViewBuilder
    private var input: some View {
        let hint = Text(verbatim: prompt).foregroundStyle(Color.tertiaryInk)
        if isSecret {
            SecureField(text: $text, prompt: hint) { Text(label) }
        } else if let lines {
            TextField(text: $text, prompt: hint, axis: .vertical) { Text(label) }.lineLimit(lines)
        } else if let selection {
            TextField(text: $text, selection: selection, prompt: hint) { Text(label) }
        } else {
            TextField(text: $text, prompt: hint) { Text(label) }
        }
    }
}

extension Field where Trailing == EmptyView {
    init(
        _ label: LocalizedStringResource, text: Binding<String>, prompt: String = "", mono: Bool = false,
        error: LocalizedStringResource? = nil, help: LocalizedStringResource? = nil,
        info: LocalizedStringResource? = nil, selection: Binding<TextSelection?>? = nil, id: ID,
        focus: FocusState<ID?>.Binding
    ) {
        self.init(
            label: label, text: text, prompt: prompt, mono: mono, error: error, help: help, info: info,
            selection: selection, id: id, focus: focus, trailing: { EmptyView() })
    }
}

/// A field of several lines, for notes. `↵` goes to the next line here,
/// which is why forms save with `⌘↵`.
struct TextArea<ID: Hashable>: View {
    let label: LocalizedStringResource
    @Binding var text: String
    var lines = 3
    let id: ID
    var focus: FocusState<ID?>.Binding

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            SystemLabel(label)
            TextEditor(text: $text)
                .font(Theme.sans(14))
                .foregroundStyle(Color.ink)
                .tint(Color.ink)
                .scrollContentBackground(.hidden)
                .scrollIndicators(.never)
                .focused(focus, equals: id)
                // The system's editor keeps 5 points of its own on each side.
                .padding(.horizontal, 7)
                .padding(.vertical, 9)
                .frame(height: CGFloat(18 + 20 * lines))
                .background(isFocused ? Color.paper : Color.surface)
                .border(isFocused ? Color.ink : Color.hairline, width: isFocused ? 2 : 1)
                .accessibilityLabel(Text(label))
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private var isFocused: Bool { focus.wrappedValue == id }
}
