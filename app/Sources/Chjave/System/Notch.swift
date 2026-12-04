import AppKit

extension NSScreen {
    /// The size of the notch of a MacBook screen, in points. Nil on a screen
    /// without one.
    ///
    /// macOS does not name the notch: it gives the two free areas of the menu
    /// bar, left and right of it. The notch is what lies between them.
    var notchSize: CGSize? {
        guard safeAreaInsets.top > 0, let left = auxiliaryTopLeftArea, let right = auxiliaryTopRightArea else {
            return nil
        }
        let width = frame.width - left.width - right.width
        return width > 0 ? CGSize(width: width, height: safeAreaInsets.top) : nil
    }
}
