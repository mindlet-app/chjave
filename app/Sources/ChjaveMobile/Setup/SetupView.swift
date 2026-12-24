import SwiftUI
import UniformTypeIdentifiers

/// The first launch, four steps. Each says what it does, why, and what
/// never leaves the iPhone.
struct SetupView: View {
    @State private var setup: SetupModel

    init(vault: VaultModel) {
        _setup = State(initialValue: SetupModel(vault: vault))
    }

    var body: some View {
        VStack(spacing: 0) {
            StepHeader(step: setup.step)
            ScrollView {
                VStack(alignment: .leading, spacing: 20) {
                    switch setup.step {
                    case .remote: RemoteStep(setup: setup)
                    case .key: KeyStep(setup: setup)
                    case .unlock: UnlockStep(setup: setup)
                    case .ready: ReadyStep(setup: setup)
                    }
                    if let failure = setup.failure {
                        Notice(text: failure, kind: .danger)
                    }
                }
                .padding(20)
            }
            .scrollDismissesKeyboard(.interactively)
        }
        .background(Color.paper)
        .animation(.default, value: setup.step)
    }
}

/// "STEP 2 OF 4", and four segments that fill.
struct StepHeader: View {
    let step: SetupModel.Step

    var body: some View {
        VStack(spacing: 0) {
            HStack(spacing: 8) {
                Mark(size: 12)
                if step == .ready {
                    SystemLabel("Ready", color: .ink)
                } else {
                    SystemLabel("Step \(step.rawValue) of 3", color: .ink)
                }
                Spacer()
                HStack(spacing: 4) {
                    ForEach(1...3, id: \.self) { index in
                        Rectangle()
                            .fill(index <= step.rawValue ? Color.ink : Color.hairline)
                            .frame(width: 20, height: 3)
                    }
                }
                .accessibilityHidden(true)
            }
            .padding(.horizontal, 20)
            .padding(.vertical, 14)
            Rule()
        }
    }
}

/// The title and the sentence that open each step.
struct StepTitle: View {
    let title: LocalizedStringKey
    let text: LocalizedStringKey

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text(title)
                .font(.inter(28, relativeTo: .largeTitle))
                .foregroundStyle(.ink)
                .accessibilityAddTraits(.isHeader)
            Text(text)
                .font(.inter(16))
                .foregroundStyle(.secondaryInk)
                .fixedSize(horizontal: false, vertical: true)
        }
    }
}

/// A bordered box with a thick left rule: what to know before going on.
struct Notice: View {
    enum Kind { case info, danger }

    let text: String
    var kind: Kind = .info

    var body: some View {
        HStack(alignment: .top, spacing: 10) {
            Icon(kind == .danger ? .Icons.warn : .Icons.info, size: 16)
                .padding(.top, 2)
            Text(verbatim: text)
                .font(.inter(15))
                .fixedSize(horizontal: false, vertical: true)
        }
        .foregroundStyle(kind == .danger ? Color.danger : .ink)
        .padding(14)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Color.surface)
        .overlay(alignment: .leading) {
            Rectangle().fill(kind == .danger ? Color.danger : .ink).frame(width: 3)
        }
    }
}

/// A text field of the setup: a mono label, the field, a 1 point border.
struct SetupField: View {
    let label: LocalizedStringKey
    let prompt: LocalizedStringKey
    @Binding var text: String
    var secure = false

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            SystemLabel(label)
            Group {
                if secure {
                    SecureField(prompt, text: $text)
                } else {
                    TextField(prompt, text: $text)
                }
            }
            .font(.mono(15, weight: .regular, relativeTo: .body))
            .textInputAutocapitalization(.never)
            .autocorrectionDisabled()
            .padding(.horizontal, 12)
            .frame(minHeight: 48)
            .background(Color.surface)
            .border(Color.hairline, width: 1)
        }
    }
}
