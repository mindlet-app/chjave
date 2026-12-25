import SwiftUI

/// A 1 point line. `strong` uses the ink, otherwise the quiet hairline.
struct Rule: View {
    var strong = false

    var body: some View {
        Rectangle()
            .fill(strong ? Color.ink : Color.hairline)
            .frame(height: 1)
    }
}

/// An icon of the kit, in its square, tinted like text.
struct Icon: View {
    #if os(macOS)
    static let standardSize: CGFloat = 16
    #else
    /// Fingers and longer distances: a little larger than on the Mac.
    static let standardSize: CGFloat = 18
    #endif

    let image: ImageResource
    var size = standardSize

    init(_ image: ImageResource, size: CGFloat = standardSize) {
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
