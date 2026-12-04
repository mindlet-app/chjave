import SwiftUI

/// The fixed measures and the two voices of the interface.
///
/// Inter carries what people read. JetBrains Mono, in capitals, carries what
/// the system says: labels, counts, keys.
///
/// Colours and icons are not here: they live in Assets.xcassets, exported
/// from the design kit by `design/export_app_assets.py`. Xcode turns them
/// into Swift symbols: `Color.paper`, `Image(.Icons.search)`.
enum Theme {
    /// The base unit. Every gap and size is a multiple of it, or its half.
    static let unit: CGFloat = 8
    /// Outer margin of the panel.
    static let margin: CGFloat = 20
    /// Width of the floating panel, as in the mockups.
    static let panelWidth: CGFloat = 640
    /// Height of one line of the list.
    static let rowHeight: CGFloat = 44
    /// The list shows seven lines, with a 1 point line between them.
    static let listHeight: CGFloat = rowHeight * 7 + 6

    static func sans(_ size: CGFloat, weight: Font.Weight = .regular) -> Font {
        .custom("Inter", fixedSize: size).weight(weight)
    }

    static func mono(_ size: CGFloat, weight: Font.Weight = .medium) -> Font {
        .custom("JetBrains Mono", fixedSize: size).weight(weight)
    }
}

/// A system label: small mono capitals, slightly spaced.
struct SystemLabel: View {
    private let text: Text
    private let color: Color

    init(_ resource: LocalizedStringResource, color: Color = .secondaryInk) {
        self.text = Text(resource)
        self.color = color
    }

    init(verbatim: String, color: Color = .secondaryInk) {
        self.text = Text(verbatim: verbatim)
        self.color = color
    }

    var body: some View {
        text
            .font(Theme.mono(10.5))
            .textCase(.uppercase)
            .kerning(0.84)
            .foregroundStyle(color)
            .lineLimit(1)
    }
}

/// A 1 point line. `strong` uses the ink, otherwise the quiet hairline.
struct Rule: View {
    var strong = false

    var body: some View {
        Rectangle()
            .fill(strong ? Color.ink : Color.hairline)
            .frame(height: 1)
    }
}

/// A keyboard key, drawn as a small bordered box. `solid` fills it, for the
/// key of the selected line.
struct KeyCap: View {
    let key: String
    var solid = false
    var color: Color = .ink

    var body: some View {
        Text(verbatim: key)
            .font(Theme.mono(10))
            .foregroundStyle(solid ? Color.paperOnInk : color)
            .padding(.horizontal, 5)
            .padding(.vertical, 1)
            .background(solid ? Color.onHighlight : Color.clear)
            .border(solid ? Color.clear : color, width: 1)
    }
}

extension Color {
    /// Light text on the dark fill of a solid key. The same in both themes:
    /// the key sits on the green selection, which does not change either.
    static let paperOnInk = Color(red: 0xF5 / 255, green: 0xF3 / 255, blue: 0xEC / 255)
}

/// A key and what it does, as in the footer: `ESC` close.
struct KeyHint: View {
    let key: String
    let action: LocalizedStringResource

    var body: some View {
        HStack(spacing: 6) {
            KeyCap(key: key)
            SystemLabel(action)
        }
    }
}

/// A small bordered word: 2FA, a count…
struct Tag: View {
    let text: LocalizedStringResource
    /// Nil draws the quiet version: grey text, hairline border.
    var color: Color?

    var body: some View {
        Text(text)
            .font(Theme.mono(10))
            .textCase(.uppercase)
            .kerning(0.6)
            .foregroundStyle(color ?? .secondaryInk)
            .padding(.horizontal, 6)
            .padding(.vertical, 2)
            .border(color ?? .hairline, width: 1)
    }
}

/// The provisional sign of Chjave: a dark square with a green heart.
/// It keeps its colours in both themes; in the dark one a light edge
/// separates it from the background.
struct Mark: View {
    var size: CGFloat = 12

    var body: some View {
        Rectangle()
            .fill(Color.onHighlight)
            .frame(width: size, height: size)
            .overlay(Rectangle().fill(Color.highlight).frame(width: size / 2, height: size / 2))
            .border(Color.ink, width: 1)
            .accessibilityHidden(true)
    }
}

/// An icon of the kit, in its 16 point square, tinted like text.
struct Icon: View {
    let image: ImageResource
    var size: CGFloat = 16

    init(_ image: ImageResource, size: CGFloat = 16) {
        self.image = image
        self.size = size
    }

    var body: some View {
        Image(image)
            .resizable()
            .frame(width: size, height: size)
            .accessibilityHidden(true)
    }
}

/// A thin bar that fills or empties: a countdown, a progress.
struct ProgressBar: View {
    /// From 0 to 1.
    let fraction: Double
    var color: Color = .ink
    var track: Color = .hairline
    var height: CGFloat = 4

    var body: some View {
        GeometryReader { area in
            Rectangle()
                .fill(color)
                .frame(width: max(0, area.size.width * min(max(fraction, 0), 1)))
        }
        .frame(height: height)
        .background(track)
        .accessibilityHidden(true)
    }
}

/// The 8 point square that says how the sync is doing, with its label.
struct SyncIndicator: View {
    let badge: SyncBadge
    var isLocked = false

    var body: some View {
        HStack(spacing: 8) {
            SystemLabel(label)
            Rectangle()
                .fill(fill)
                .frame(width: 8, height: 8)
                .border(Color.ink, width: 1)
                .accessibilityHidden(true)
        }
    }

    private var label: LocalizedStringResource {
        if isLocked { return .lockLocked }
        return switch badge {
        case .upToDate: .syncUpToDate
        case .toSend(let count): .syncToSend(count: count)
        case .syncing: .syncSyncing
        case .offline(let waiting): waiting > 0 ? .syncOfflineWaiting(count: waiting) : .syncOffline
        case .conflict: .syncConflict
        case .failed: .syncFailed
        case .localOnly: .syncLocalOnly
        }
    }

    /// Full ink when all is well, green when something is about to leave,
    /// empty when nothing can move, red when it needs you.
    private var fill: Color {
        if isLocked { return .clear }
        return switch badge {
        case .upToDate: .ink
        case .toSend, .syncing: .highlight
        case .offline, .localOnly: .clear
        case .conflict, .failed: .danger
        }
    }
}

/// A full-width message when there is no list to show: a label, a sentence,
/// what to do.
struct Message: View {
    let label: LocalizedStringResource
    let title: LocalizedStringResource
    let detail: LocalizedStringResource
    var technical: String?
    var isError = false

    init(label: LocalizedStringResource, title: LocalizedStringResource, detail: LocalizedStringResource) {
        self.label = label
        self.title = title
        self.detail = detail
    }

    init(_ failure: Failure) {
        label = failure.label
        title = failure.title
        detail = failure.detail
        technical = failure.technical
        isError = true
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            if isError {
                Icon(.Icons.warn, size: 24).foregroundStyle(Color.danger)
            }
            SystemLabel(label, color: isError ? .danger : .secondaryInk)
            Text(title)
                .font(Theme.sans(20, weight: .medium))
                .foregroundStyle(Color.ink)
            Text(detail)
                .font(Theme.sans(14))
                .foregroundStyle(Color.secondaryInk)
                .lineSpacing(4)
                .frame(maxWidth: 520, alignment: .leading)
            if let technical, !technical.isEmpty {
                Text(verbatim: technical)
                    .font(Theme.mono(11, weight: .regular))
                    .foregroundStyle(Color.tertiaryInk)
                    .lineLimit(3)
                    .textSelection(.enabled)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.horizontal, Theme.margin)
        .padding(.vertical, 36)
    }
}
