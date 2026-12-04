import SwiftUI

/// A thin line with a square handle: pick a whole number in a range.
struct LineSlider: View {
    @Binding var value: Int
    let range: ClosedRange<Int>
    let label: LocalizedStringResource

    var body: some View {
        GeometryReader { area in
            let travel = max(area.size.width - 10, 1)
            let span = Double(max(range.upperBound - range.lowerBound, 1))
            let fraction = Double(value - range.lowerBound) / span
            ZStack(alignment: .leading) {
                Rectangle().fill(Color.hairline).frame(height: 2)
                Rectangle().fill(Color.ink).frame(width: travel * fraction + 5, height: 2)
                Rectangle().fill(Color.ink).frame(width: 10, height: 18).offset(x: travel * fraction)
            }
            .frame(height: 18)
            .contentShape(Rectangle())
            .gesture(
                DragGesture(minimumDistance: 0).onChanged { drag in
                    let picked = Double(range.lowerBound) + Double((drag.location.x - 5) / travel) * span
                    value = min(max(Int(picked.rounded()), range.lowerBound), range.upperBound)
                })
        }
        .frame(height: 18)
        .accessibilityElement()
        .accessibilityLabel(Text(label))
        .accessibilityValue(Text(verbatim: "\(value)"))
        .accessibilityAdjustableAction { direction in
            let next = direction == .increment ? value + 1 : value - 1
            value = min(max(next, range.lowerBound), range.upperBound)
        }
    }
}
