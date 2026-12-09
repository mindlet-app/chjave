import ChjaveCore
import SwiftUI

/// The generator: a password made at once, its strength in bits, the
/// recipe under it. The recipe is kept for the next time.
struct GeneratorSheet: View {
    @Environment(\.dismiss) private var dismiss
    @State private var generator = Generator()
    @State private var made: GeneratedPassword?
    let use: (String) -> Void

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(alignment: .leading, spacing: 20) {
                    VStack(alignment: .leading, spacing: 8) {
                        HStack(spacing: 8) {
                            Text(verbatim: made?.password ?? "")
                                .font(.mono(18, weight: .regular, relativeTo: .body))
                                .foregroundStyle(.ink)
                                .lineLimit(2)
                                .minimumScaleFactor(0.7)
                                .textSelection(.enabled)
                                .contentTransition(.opacity)
                                .frame(maxWidth: .infinity, alignment: .leading)
                            IconButton(icon: .Icons.sync, label: "Another password", bordered: false) {
                                remake()
                            }
                        }
                        .padding(.leading, 12)
                        .frame(minHeight: 56)
                        .border(Color.ink, width: 1)
                        if let made {
                            HStack(spacing: 8) {
                                HStack(spacing: 3) {
                                    ForEach(0..<4, id: \.self) { index in
                                        Rectangle()
                                            .fill(index < StrengthLine.level(made.strength) ? Color.ink : .hairline)
                                            .frame(width: 22, height: 3)
                                    }
                                }
                                .accessibilityHidden(true)
                                SystemLabel("\(StrengthLine.word(made.strength)) · \(Int(made.entropyBits)) bits")
                            }
                        }
                    }

                    Picker("Kind", selection: $generator.kind) {
                        Text("Random").tag(Generator.Kind.random)
                        Text("PIN code").tag(Generator.Kind.pin)
                    }
                    .pickerStyle(.segmented)

                    VStack(alignment: .leading, spacing: 6) {
                        HStack {
                            SystemLabel("Length")
                            Spacer()
                            Text(verbatim: "\(Int(generator.length))")
                                .font(.mono(15, relativeTo: .body))
                                .monospacedDigit()
                        }
                        Slider(
                            value: $generator.length,
                            in: Double(generator.lengthRange.lowerBound)...Double(generator.lengthRange.upperBound),
                            step: 1
                        )
                        .tint(.ink)
                        .accessibilityLabel(Text("Length"))
                    }

                    if generator.kind == .random {
                        VStack(spacing: 0) {
                            Toggle("Digits", isOn: $generator.digits)
                                .padding(.vertical, 10)
                            Rule()
                            Toggle("Symbols", isOn: $generator.symbols)
                                .padding(.vertical, 10)
                            Rule()
                            Toggle("Avoid look-alikes (0 O, 1 l I)", isOn: $generator.avoidLookalikes)
                                .padding(.vertical, 10)
                        }
                        .tint(.ink)
                    }
                }
                .font(.inter(17))
                .foregroundStyle(.ink)
                .padding(20)
            }
            .background(Color.paper)
            .safeAreaInset(edge: .bottom) {
                Button("Use this password") {
                    if let made { use(made.password) }
                    dismiss()
                }
                .buttonStyle(.chjave)
                .disabled(made == nil)
                .padding(.horizontal, 20)
                .padding(.vertical, 12)
                .background(Color.paper)
            }
            .navigationTitle("Generator")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Cancel", role: .cancel) { dismiss() }
                }
            }
        }
        .presentationDetents([.large])
        .onAppear(perform: remake)
        .onChange(of: generator.recipe) { remake() }
    }

    private func remake() {
        withAnimation(.easeOut(duration: 0.15)) {
            made = generator.make()
        }
    }
}
