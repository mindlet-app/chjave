import SwiftUI

/// An on/off switch: a square knob in a small box. On, the box takes the
/// accent and the knob slides to the right.
struct Switch: View {
    @Binding var isOn: Bool
    /// What it turns on, for VoiceOver: the switch itself shows no text.
    let label: LocalizedStringResource

    @Environment(\.isEnabled) private var isEnabled

    var body: some View {
        Button {
            isOn.toggle()
        } label: {
            Rectangle()
                .fill(isOn ? Color.onHighlight : Color.secondaryInk)
                .frame(width: 14, height: 14)
                .padding(2)
                .frame(width: 34, height: 18, alignment: isOn ? .trailing : .leading)
                .background(isOn ? Color.highlight : Color.surface)
                .border(isOn ? Color.ink : Color.hairline, width: 1)
                .opacity(isEnabled ? 1 : 0.4)
                .contentShape(Rectangle())
        }
        .buttonStyle(PressedStyle())
        .accessibilityLabel(Text(label))
        .accessibilityAddTraits(.isToggle)
        .accessibilityValue(Text(isOn ? .switchOn : .switchOff))
    }
}
