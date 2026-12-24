import SwiftUI

/// A sheet: what Chjave draws over a window when a decision has to be made
/// before anything else. Square, with an ink border; the window behind it
/// darkens.
///
/// It is drawn inside the window, not as a system sheet: the content stays
/// visible around it, and the same keys keep working.
///
/// It is never taller than the window: the title and the buttons stay in
/// sight, and what is between them scrolls.
struct SheetFrame<Content: View, Info: View, Buttons: View>: View {
    let kicker: LocalizedStringResource
    let title: Text
    var width: CGFloat = 640
    /// The field that has the keyboard, by its `id`: scrolled into sight.
    var focused: AnyHashable?
    @ViewBuilder var content: () -> Content
    /// The quiet left end of the footer: who can read, a reminder.
    @ViewBuilder var info: () -> Info
    @ViewBuilder var buttons: () -> Buttons

    /// How tall the content is when nothing is cut.
    @State private var contentHeight: CGFloat?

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
            ScrollViewReader { scroll in
                ScrollView {
                    VStack(alignment: .leading, spacing: 18, content: content)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .padding(.horizontal, 24)
                        .padding(.top, 20)
                        .padding(.bottom, 22)
                        .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { contentHeight = $0 }
                }
                .scrollBounceBehavior(.basedOnSize)
                .onChange(of: focused) {
                    if let focused { scroll.scrollTo(focused) }
                }
            }
            // As tall as its content, or as the window allows.
            .frame(maxHeight: contentHeight)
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
        .frame(maxWidth: width)
        .background(Color.paper)
        .border(Color.ink, width: 1)
        // One shadow for the whole sheet, not one per element inside it.
        .compositingGroup()
        .shadow(color: Color.scrim.opacity(0.33), radius: 22, y: 18)
        .accessibilityAddTraits(.isModal)
    }
}
