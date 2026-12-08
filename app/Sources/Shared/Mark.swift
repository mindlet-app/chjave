import SwiftUI

/// The sign of Chjave: a square C that keeps a violet square, with a door
/// on its right side, the only way out. Built on 8 units: stroke 2, heart
/// 2, door 2 (see design/brand/README.md). Ink on paper in both themes, the
/// heart in the accent.
struct Mark: View {
    var size: CGFloat = 12

    var body: some View {
        Canvas { context, canvas in
            let u = canvas.width / 8
            context.fill(Self.c(unit: u), with: .color(.ink))
            context.fill(Path(CGRect(x: 3 * u, y: 3 * u, width: 2 * u, height: 2 * u)), with: .color(.highlight))
        }
        .frame(width: size, height: size)
        .accessibilityHidden(true)
    }

    /// The C alone, for a canvas `8 × unit` wide: top, bottom, left side,
    /// and the right side cut by the door.
    nonisolated static func c(unit u: CGFloat, origin: CGPoint = .zero, door: Bool = true) -> Path {
        var path = Path()
        let rects = [
            CGRect(x: 0, y: 0, width: 8 * u, height: 2 * u), CGRect(x: 0, y: 6 * u, width: 8 * u, height: 2 * u),
            CGRect(x: 0, y: 2 * u, width: 2 * u, height: 4 * u),
        ] + (door
            ? [CGRect(x: 6 * u, y: 2 * u, width: 2 * u, height: u), CGRect(x: 6 * u, y: 5 * u, width: 2 * u, height: u)]
            : [CGRect(x: 6 * u, y: 2 * u, width: 2 * u, height: 4 * u)])
        for rect in rects { path.addRect(rect.offsetBy(dx: origin.x, dy: origin.y)) }
        return path
    }
}
