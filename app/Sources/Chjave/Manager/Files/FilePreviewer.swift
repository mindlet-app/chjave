import AppKit
import Quartz

/// Shows one file in clear with Quick Look, and tells when it is closed.
///
/// SwiftUI has a modifier for that, but it leaves the panel on screen when
/// its view goes away at the same moment: once locked, Chjave would still
/// show the file. This one sits in the responder chain of the window, where
/// Quick Look looks for who controls its panel.
@MainActor
final class FilePreviewer: NSResponder, @preconcurrency QLPreviewPanelDataSource {
    /// Called when the person closes the panel, not after `close()`.
    var closed: () -> Void = {}
    private var file: URL?

    /// Joins the responder chain of `window`.
    func join(_ window: NSWindow) {
        nextResponder = window.nextResponder
        window.nextResponder = self
    }

    func show(_ file: URL) {
        self.file = file
        guard let panel = QLPreviewPanel.shared() else { return }
        panel.updateController()
        panel.makeKeyAndOrderFront(nil)
        if panel.dataSource === self { panel.reloadData() }
    }

    func close() {
        file = nil
        guard QLPreviewPanel.sharedPreviewPanelExists(), let panel = QLPreviewPanel.shared() else { return }
        panel.orderOut(nil)
    }

    // MARK: The panel

    // AppKit calls these three on the main thread, without saying so to Swift.

    override nonisolated func acceptsPreviewPanelControl(_ panel: QLPreviewPanel!) -> Bool {
        MainActor.assumeIsolated { file != nil }
    }

    override nonisolated func beginPreviewPanelControl(_ panel: QLPreviewPanel!) {
        MainActor.assumeIsolated { QLPreviewPanel.shared().dataSource = self }
    }

    override nonisolated func endPreviewPanelControl(_ panel: QLPreviewPanel!) {
        MainActor.assumeIsolated {
            QLPreviewPanel.shared().dataSource = nil
            guard file != nil else { return }
            file = nil
            closed()
        }
    }

    func numberOfPreviewItems(in panel: QLPreviewPanel!) -> Int {
        file == nil ? 0 : 1
    }

    func previewPanel(_ panel: QLPreviewPanel!, previewItemAt index: Int) -> (any QLPreviewItem)! {
        file.map { $0 as NSURL }
    }
}
