import SwiftUI

/// One line of a sidebar: an icon, a name, and at the end its key or a
/// count. The main window and the Settings window share it.
struct SidebarRow: View {
    let icon: ImageResource
    let title: Text
    var key: String?
    var count: Int?
    /// The colour of the count: grey, or a colour when it asks for action.
    var countColor: Color = .secondaryInk
    let isOn: Bool
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            HStack(spacing: 10) {
                Icon(icon).foregroundStyle(isOn ? Color.ink : Color.secondaryInk)
                title
                    .font(Theme.sans(13, weight: isOn ? .semibold : .regular))
                    .foregroundStyle(Color.ink)
                    .lineLimit(1)
                Spacer(minLength: 4)
                if let key { KeyCap(key: key, color: .secondaryInk) }
                if let count {
                    Text(verbatim: "\(count)").font(Theme.mono(11, weight: countColor == .secondaryInk ? .regular : .semibold))
                        .foregroundStyle(countColor)
                }
            }
            .padding(.leading, 16)
            .padding(.trailing, 12)
            .frame(height: 30)
            // The chosen line: paper, with an ink edge.
            .background(isOn ? Color.paper : Color.clear)
            .overlay(alignment: .leading) { Rectangle().fill(isOn ? Color.ink : Color.clear).frame(width: 3) }
            .contentShape(Rectangle())
        }
        .buttonStyle(PressedStyle())
        .accessibilityAddTraits(isOn ? .isSelected : [])
    }
}
