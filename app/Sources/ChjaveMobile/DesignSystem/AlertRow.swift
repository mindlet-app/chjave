import SwiftUI

/// A line of a list that asks for something, and opens what settles it: a
/// colour on its edge, what happens, and what to do when it does not go
/// without saying.
struct AlertRow: View {
    let icon: ImageResource
    let title: LocalizedStringKey
    var detail: LocalizedStringKey?
    var iconColor: Color = .ink
    var edge: Color = .warning
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            HStack(spacing: 12) {
                Icon(icon)
                    .foregroundStyle(iconColor)
                VStack(alignment: .leading, spacing: 2) {
                    Text(title)
                        .font(.inter(16, weight: .semibold))
                        .foregroundStyle(.ink)
                    if let detail {
                        Text(detail)
                            .font(.inter(14))
                            .foregroundStyle(.secondaryInk)
                    }
                }
                .multilineTextAlignment(.leading)
                Spacer(minLength: 8)
                Icon(.Icons.right, size: 14)
                    .foregroundStyle(.ink)
            }
            .padding(14)
            .background(Color.surface)
            .overlay(alignment: .leading) {
                Rectangle().fill(edge).frame(width: 3)
            }
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .listRowInsets(EdgeInsets(top: 8, leading: 20, bottom: 8, trailing: 20))
        .listRowSeparator(.hidden)
        .listRowBackground(Color.paper)
    }
}
