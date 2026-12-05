import SwiftUI

/// A line that says where things stand, inside a view: a thick edge in the
/// colour of its kind, an icon, one or two sentences.
struct Banner: View {
    enum Kind {
        case info, warning, danger

        var color: Color {
            switch self {
            case .info: .ink
            case .warning: .warning
            case .danger: .danger
            }
        }
    }

    private let text: Text
    private let kind: Kind

    init(_ text: LocalizedStringResource, kind: Kind = .info) {
        self.text = Text(text)
        self.kind = kind
    }

    /// Words already put together: a sentence and its details.
    init(text: Text, kind: Kind = .info) {
        self.text = text
        self.kind = kind
    }

    /// An error, in place: what happened, then what to do.
    init(_ failure: Failure) {
        var text = Text(failure.title).fontWeight(.semibold) + Text(verbatim: " ") + Text(failure.detail)
        if let technical = failure.technical, !technical.isEmpty {
            text = text + Text(verbatim: " " + technical).font(Theme.mono(11, weight: .regular))
        }
        self.text = text
        kind = .danger
    }

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: 10) {
            Icon(kind == .info ? .Icons.info : .Icons.warn)
                .foregroundStyle(kind == .danger ? Color.danger : Color.ink)
                .alignmentGuide(.firstTextBaseline) { $0[.bottom] - 3 }
            text
                .font(Theme.sans(13))
                .foregroundStyle(Color.ink)
                .lineSpacing(2)
                .fixedSize(horizontal: false, vertical: true)
                .frame(maxWidth: .infinity, alignment: .leading)
        }
        .padding(.leading, 16)
        .padding(.trailing, 12)
        .padding(.vertical, 10)
        .background(Color.surface)
        .overlay(alignment: .leading) { Rectangle().fill(kind.color).frame(width: 4) }
    }
}
