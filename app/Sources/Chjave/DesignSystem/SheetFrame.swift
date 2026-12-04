import SwiftUI

/// A sheet: what Chjave draws over a window when a decision has to be made
/// before anything else. Square, with an ink border; the window behind it
/// darkens.
///
/// It is drawn inside the window, not as a system sheet: the content stays
/// visible around it, and the same keys keep working.
struct SheetFrame<Content: View, Info: View, Buttons: View>: View {
    let kicker: LocalizedStringResource
    let title: Text
    var width: CGFloat = 640
    @ViewBuilder var content: () -> Content
    /// The quiet left end of the footer: who can read, a reminder.
    @ViewBuilder var info: () -> Info
    @ViewBuilder var buttons: () -> Buttons

    var body: some View {
        VStack(spacing: 0) {
            VStack(alignment: .leading, spacing: 4) {
                SystemLabel(kicker)
                title
                    .font(Theme.sans(19, weight: .semibold))
                    .foregroundStyle(Color.ink)
                    .fixedSize(horizontal: false, vertical: true)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.horizontal, 24)
            .padding(.top, 20)
            .padding(.bottom, 18)
            Rule(strong: true)
            VStack(alignment: .leading, spacing: 18, content: content)
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.horizontal, 24)
                .padding(.top, 20)
                .padding(.bottom, 22)
            Rule()
            HStack(spacing: 10) {
                info()
                Spacer(minLength: 10)
                buttons()
            }
            .padding(.horizontal, 24)
            .padding(.vertical, 12)
            .background(Color.surface)
        }
        .frame(width: width)
        .background(Color.paper)
        .border(Color.ink, width: 1)
        // One shadow for the whole sheet, not one per element inside it.
        .compositingGroup()
        .shadow(color: Color.scrim.opacity(0.33), radius: 22, y: 18)
        .accessibilityAddTraits(.isModal)
    }
}

extension Color {
    /// The veil between a sheet and the window under it. Dark in both themes.
    static let scrim = Color(red: 0x0B / 255, green: 0x0C / 255, blue: 0x0F / 255)
}
