import SwiftUI

/// One line of an entry: a mono label above, the value, the actions on the
/// right, a hairline under it.
struct FieldRow<Value: View, Trailing: View>: View {
    let label: LocalizedStringKey
    @ViewBuilder let value: Value
    @ViewBuilder let trailing: Trailing

    init(label: LocalizedStringKey, @ViewBuilder value: () -> Value, @ViewBuilder trailing: () -> Trailing) {
        self.label = label
        self.value = value()
        self.trailing = trailing()
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack(alignment: .center, spacing: 4) {
                VStack(alignment: .leading, spacing: 6) {
                    SystemLabel(label)
                    value
                }
                Spacer(minLength: 8)
                trailing
            }
            .padding(.horizontal, 20)
            .padding(.vertical, 14)
            Rule()
        }
    }
}

extension FieldRow where Trailing == EmptyView {
    init(label: LocalizedStringKey, @ViewBuilder value: () -> Value) {
        self.init(label: label, value: value, trailing: { EmptyView() })
    }
}
