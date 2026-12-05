import SwiftUI

/// One choice among a few: joined cells, the chosen one filled.
struct Segmented<Value: Hashable>: View {
    let options: [(value: Value, label: LocalizedStringResource)]
    @Binding var selection: Value

    var body: some View {
        HStack(spacing: 0) {
            ForEach(Array(options.enumerated()), id: \.element.value) { index, option in
                let isOn = option.value == selection
                Button {
                    selection = option.value
                } label: {
                    Text(option.label)
                        .font(Theme.sans(12, weight: .medium))
                        .foregroundStyle(isOn ? Color.onInverse : Color.ink)
                        .lineLimit(1)
                        .padding(.horizontal, 12)
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 6)
                        .background(isOn ? Color.inverse : Color.clear)
                        .overlay(alignment: .leading) {
                            if index > 0 { Rectangle().fill(Color.ink).frame(width: 1) }
                        }
                        .contentShape(Rectangle())
                }
                .buttonStyle(PressedStyle())
                .accessibilityAddTraits(isOn ? .isSelected : [])
            }
        }
        .border(Color.ink, width: 1)
    }
}
