import SwiftUI

/// The title and the sentence that open a step.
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
