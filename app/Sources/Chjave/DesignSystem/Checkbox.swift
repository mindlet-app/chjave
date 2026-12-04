import SwiftUI

/// A square check box with its label. Click anywhere on the line.
struct Checkbox: View {
    @Binding var isOn: Bool
    let label: LocalizedStringResource
    /// A short example at the end of the line, such as `0-9`.
    var hint: String?

    var body: some View {
        Button {
            isOn.toggle()
        } label: {
            HStack(spacing: 8) {
                ZStack {
                    Rectangle().fill(isOn ? Color.inverse : Color.clear)
                    if isOn { Icon(.Icons.check, size: 12).foregroundStyle(Color.onInverse) }
                }
                .frame(width: 16, height: 16)
                .border(Color.ink, width: 1)
                Text(label).font(Theme.sans(13)).foregroundStyle(Color.ink)
                if let hint {
                    Spacer(minLength: 8)
                    Text(verbatim: hint).font(Theme.mono(11, weight: .regular)).foregroundStyle(Color.secondaryInk)
                }
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(PressedStyle())
        .accessibilityAddTraits(isOn ? .isSelected : [])
    }
}
