import SwiftUI

/// The island: what Chjave says around the notch of the screen after a copy.
///
/// It opens to say what went into the clipboard, then shrinks to two small
/// signs, one on each side of the notch: the square of Chjave, and a square
/// outline that empties until the clipboard is cleared. On a screen without
/// a notch it hangs from the middle of the menu bar and does the same.
///
/// It also says, for a moment, what happened while nobody was looking: a
/// sync that brought changes, one that failed, the lock. A click on it
/// clears the clipboard now, or opens what the notice is about.
///
/// It is black in both themes, the black of the notch, so the two read as
/// one shape. Its window is always in the light appearance: the colours "on
/// inverse" are then the light ones, made for a dark surface.
struct IslandView: View {
    let state: IslandState
    var onClick: () -> Void = {}
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        let phase = state.phase
        let size = IslandMetrics.size(phase, notch: state.notch)
        let radius = IslandMetrics.radius(phase)
        ZStack(alignment: .top) {
            signs(wing: max(0, (size.width - state.notch.width) / 2), isOpen: phase == .announcing)
                .opacity(phase == .hidden ? 0 : 1)
            words
                .opacity(phase == .announcing ? 1 : 0)
                .padding(.top, state.notch.height)
        }
        .frame(width: size.width, height: size.height, alignment: .top)
        .background(Color.island)
        .clipShape(UnevenRoundedRectangle(bottomLeadingRadius: radius, bottomTrailingRadius: radius))
        .contentShape(UnevenRoundedRectangle(bottomLeadingRadius: radius, bottomTrailingRadius: radius))
        .onTapGesture(perform: onClick)
        // Closed on a notch, the island is the notch. Elsewhere it is gone.
        .opacity(phase == .hidden && !state.hasNotch ? 0 : 1)
        .frame(width: IslandMetrics.canvas.width, height: IslandMetrics.canvas.height, alignment: .top)
        // No movement for who asked macOS for less of it.
        .animation(reduceMotion ? nil : .spring(response: 0.36, dampingFraction: 0.8), value: phase)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(state.notice.map { Text(verbatim: $0.title) } ?? Text(state.banner?.title ?? .noticeClearedTitle))
        .accessibilityHidden(phase == .hidden)
    }

    /// The row at the height of the notch: one sign on each side of it.
    private func signs(wing: CGFloat, isOpen: Bool) -> some View {
        HStack(spacing: 0) {
            Rectangle()
                .fill(state.notice?.tone == .warning ? Color.warning : Color.highlightOnInverse)
                .frame(width: 8, height: 8)
                .padding(.leading, 16)
                .frame(width: wing, alignment: .leading)
            Color.clear.frame(width: state.notch.width)
            // A `ZStack` and not a `Group`: with nothing to count down, the
            // right side must still take its room.
            ZStack {
                if state.notice == nil, let banner = state.banner, banner.copy?.expiresAt != nil {
                    Countdown(banner: banner, showsSeconds: isOpen)
                }
            }
            .padding(.trailing, 15)
            .frame(width: wing, alignment: .trailing)
        }
        .frame(height: state.notch.height)
    }

    /// The two lines under the notch. Their width does not change while the
    /// island opens, so the text does not move: it is only uncovered.
    private var words: some View {
        VStack(alignment: .leading, spacing: 3) {
            if let notice = state.notice {
                SystemLabel(verbatim: notice.title, color: .onInverse)
                second(notice.detail)
            } else if let banner = state.banner {
                SystemLabel(banner.title, color: .onInverse)
                // Under the pointer, the island says what a click does.
                second(state.isHovered ? String(localized: .islandClearNow) : banner.origin)
            }
        }
        .padding(.horizontal, 16)
        .padding(.top, 5)
        .frame(
            width: IslandMetrics.size(.announcing, notch: state.notch).width, height: IslandMetrics.textHeight,
            alignment: .topLeading)
    }
}

private func second(_ text: String) -> some View {
    Text(verbatim: text)
        .font(Theme.sans(13))
        .foregroundStyle(Color.onInverseSecondary)
        .lineLimit(1)
        .truncationMode(.middle)
}

/// The time a secret has left in the clipboard: a square outline that
/// empties, and the seconds beside it while the island is open.
private struct Countdown: View {
    let banner: ClipboardModel.Banner
    let showsSeconds: Bool

    var body: some View {
        // Redrawn five times a second: the outline empties smoothly.
        TimelineView(.periodic(from: .now, by: 0.2)) { timeline in
            HStack(spacing: 8) {
                if showsSeconds {
                    Text(verbatim: "\(seconds(at: timeline.date))")
                        .font(Theme.mono(11))
                        .monospacedDigit()
                        .foregroundStyle(Color.onInverseSecondary)
                        .transition(.opacity)
                }
                SquareTimer(fraction: banner.remaining(at: timeline.date))
            }
        }
    }

    private func seconds(at now: Date) -> Int {
        max(Int((banner.copy?.expiresAt?.timeIntervalSince(now) ?? 0).rounded(.up)), 0)
    }
}

/// A countdown drawn as the outline of a square. It is eaten clockwise from
/// its top left corner, like the hand of a clock.
struct SquareTimer: View {
    /// What is left, from 1 down to 0.
    let fraction: Double
    var size: CGFloat = 10
    var line: CGFloat = 2

    var body: some View {
        ZStack {
            outline.stroke(Color.onInverseSecondary.opacity(0.45), lineWidth: line)
            outline
                .trim(from: 1 - min(max(fraction, 0), 1), to: 1)
                .stroke(Color.highlightOnInverse, style: StrokeStyle(lineWidth: line, lineCap: .butt, lineJoin: .miter))
        }
        .frame(width: size, height: size)
        .accessibilityHidden(true)
    }

    /// Drawn inside the frame: half the line is taken off each side.
    private var outline: some Shape { Rectangle().inset(by: line / 2) }
}
