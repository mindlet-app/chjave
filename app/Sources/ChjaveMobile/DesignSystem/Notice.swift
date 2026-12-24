import SwiftUI

/// A bordered box with a thick left rule: what to know before going on.
struct Notice: View {
    enum Kind { case info, danger }

    let text: String
    var kind: Kind = .info

    var body: some View {
        HStack(alignment: .top, spacing: 10) {
            Icon(kind == .danger ? .Icons.warn : .Icons.info, size: 16)
                .padding(.top, 2)
            Text(verbatim: text)
                .font(.inter(15))
                .fixedSize(horizontal: false, vertical: true)
        }
        .foregroundStyle(kind == .danger ? Color.danger : .ink)
        .padding(14)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Color.surface)
        .overlay(alignment: .leading) {
            Rectangle().fill(kind == .danger ? Color.danger : .ink).frame(width: 3)
        }
    }
}
