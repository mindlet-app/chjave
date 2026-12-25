import ChjaveCore
import CoreGraphics
import SwiftUI

/// The entries pinned by the person: the ones of every day, before all the
/// others. Kept on this Mac beside what Chjave knows of the use, never in
/// the store, which may be shared.
extension [Entry] {
    /// The favorites by name, not by use: each one stays where the hand
    /// learnt to find it.
    var favorites: [Entry] {
        filter(\.isFavorite).sorted { a, b in
            let byName = a.name.localizedStandardCompare(b.name)
            return byName != .orderedSame ? byName == .orderedAscending : a.path < b.path
        }
    }

    /// Those used at least once, the last one first.
    var lastUsed: [Entry] {
        filter { $0.lastUsed != nil }.sorted { ($0.lastUsed ?? 0) > ($1.lastUsed ?? 0) }
    }

    /// The favorites, then the others in the order given.
    var favoritesFirst: [Entry] { favorites + filter { !$0.isFavorite } }
}

/// The entries of the menu under the icon: the favorites, then the last
/// ones used. An entry is there once.
struct QuickEntries {
    let favorites: [Entry]
    let recents: [Entry]

    init(_ entries: [Entry], favoriteLimit: Int) {
        favorites = Array(entries.favorites.prefix(favoriteLimit))
        recents = Array(entries.filter { !$0.isFavorite }.lastUsed.prefix(3))
    }

    /// How many favorites leave the menu whole on a screen this high: its
    /// other lines come first, and a menu cut at the bottom loses "Quit".
    static func limit(in height: CGFloat) -> Int {
        min(max(Int((height - 510) / 48), 0), 5)
    }
}

extension ManagerModel {
    /// `⌘D`: pins the selected entry, or takes the pin away.
    func toggleFavorite() {
        guard let entry = selectedEntry else { return }
        toggleFavorite(entry)
    }

    func toggleFavorite(_ entry: Entry) {
        Task { await vault.setFavorite(entry.path, !entry.isFavorite) }
    }
}

/// The star of a favorite: full when the entry is one, an outline to make
/// it one. Drawn rather than taken from the icons, whose lines close up at
/// this size.
struct FavoriteStar: View {
    var isOn = true
    var size: CGFloat = 11

    var body: some View {
        ZStack {
            if isOn { Star().fill() }
            Star().stroke(style: StrokeStyle(lineWidth: size / 11, lineJoin: .miter))
        }
        .frame(width: size, height: size)
        .accessibilityLabel(Text(.favoritesTitle))
        .accessibilityHidden(!isOn)
    }
}

/// Five points, as wide as they are high, inside the frame given.
private struct Star: Shape {
    nonisolated func path(in frame: CGRect) -> Path {
        let radius = min(frame.width, frame.height) / 2
        // A star stands on two points: its middle is a little lower.
        let centre = CGPoint(x: frame.midX, y: frame.midY + radius * 0.05)
        var path = Path()
        for point in 0..<10 {
            let angle = Double(point) * .pi / 5 - .pi / 2
            let distance = point.isMultiple(of: 2) ? radius : radius * 0.46
            let place = CGPoint(x: centre.x + cos(angle) * distance, y: centre.y + sin(angle) * distance)
            if point == 0 { path.move(to: place) } else { path.addLine(to: place) }
        }
        path.closeSubpath()
        return path
    }
}

/// The star that pins, with its key: at the top of an entry.
struct FavoriteButton: View {
    let isOn: Bool
    let action: () -> Void

    var body: some View {
        Button(action: action) {
            HStack(spacing: 6) {
                FavoriteStar(isOn: isOn, size: 13).frame(width: 16, height: 16)
                KeyCap(key: "⌘D")
            }
            .foregroundStyle(Color.ink)
            .padding(.horizontal, 6)
            // As high as the small button beside it.
            .frame(height: 25)
            .border(Color.ink, width: 1)
            .contentShape(Rectangle())
        }
        .buttonStyle(PressedStyle())
        .help(Text(isOn ? .favoritesRemove : .favoritesAdd))
        .accessibilityLabel(Text(isOn ? .favoritesRemove : .favoritesAdd))
    }
}
