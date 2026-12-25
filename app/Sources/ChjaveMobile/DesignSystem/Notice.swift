import SwiftUI

/// A bordered box with a thick left rule: what went wrong.
struct Notice: View {
    let text: String

    var body: some View {
        HStack(alignment: .top, spacing: 10) {
            Icon(.Icons.warn, size: 16)
                .padding(.top, 2)
            Text(verbatim: text)
                .font(.inter(15))
                .fixedSize(horizontal: false, vertical: true)
        }
        .foregroundStyle(.danger)
        .padding(14)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Color.surface)
        .overlay(alignment: .leading) {
            Rectangle().fill(Color.danger).frame(width: 3)
        }
    }
}
