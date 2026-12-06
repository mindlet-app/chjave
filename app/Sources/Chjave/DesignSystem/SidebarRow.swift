import SwiftUI

/// One line of a sidebar: an icon, a name, and at the end its key or a
/// count. The main window and the Settings window share it.
struct SidebarRow: View {
    let icon: ImageResource
    let title: Text
    var key: String?
    var count: Int?
    /// Something to act on, in orange beside the shortcut: an icon that
    /// says what, and how many.
    var reminder: Reminder?
    /// The colour of the count: grey, or a colour when it asks for action.
    var countColor: Color = .secondaryInk
    /// How many people can decrypt it, for a shared folder.
    var people: Int?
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
                    // The name is read first: the badge and the key make room.
                    .layoutPriority(1)
                Spacer(minLength: 2)
                HStack(spacing: 5) {
                    if let reminder { ReminderBadge(reminder: reminder) }
                    if let key { KeyCap(key: key, color: .secondaryInk) }
                }
                .fixedSize()
                if let people {
                    HStack(spacing: 2) {
                        Icon(.Icons.user, size: 12)
                        Text(verbatim: "\(people)").font(Theme.mono(11))
                    }
                    .foregroundStyle(Color.secondaryInk)
                    .padding(.trailing, 6)
                    .help(Text(.sidebarSharedWith(count: people)))
                }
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

/// What a line of the sidebar asks for: secrets to renew, points of the
/// health still open.
struct Reminder {
    let icon: ImageResource
    let count: Int
    /// Said in full on hover and to VoiceOver: "2 secrets à renouveler".
    let label: LocalizedStringResource
}

/// A reminder: ink on orange, square like the rest of the kit. Orange
/// alone on the sidebar would be too pale to read (2.3:1).
private struct ReminderBadge: View {
    let reminder: Reminder

    var body: some View {
        HStack(spacing: 2) {
            Icon(reminder.icon, size: 10)
            Text(verbatim: "\(reminder.count)").font(Theme.mono(11, weight: .semibold))
        }
        .foregroundStyle(Color.onWarning)
        .padding(.horizontal, 4)
        .frame(height: 18)
        .background(Color.warning)
        .help(Text(reminder.label))
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(Text(reminder.label))
    }
}
