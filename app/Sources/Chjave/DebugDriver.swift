#if DEBUG
    import AppKit

    /// Lets a script drive the panel and look at it. Debug builds only: this
    /// file is not compiled into a release.
    ///
    /// A command is a distributed notification named `app.mindlet.chjave.debug`
    /// whose object is a line of text:
    ///
    ///     show | hide | toggle
    ///     type:git            real key presses, through the search field
    ///     key:down            also `up` and `escape`
    ///     appearance:dark     also `light`
    ///     snapshot:/a/b.png   draws the panel into an image
    ///     state:/a/b.json     writes what the model holds
    @MainActor
    enum DebugDriver {
        private static var observer: NSObjectProtocol?

        static func start(panel: PanelController, store: StoreModel) {
            observer = DistributedNotificationCenter.default().addObserver(
                forName: Notification.Name("app.mindlet.chjave.debug"), object: nil, queue: .main
            ) { notification in
                guard let command = notification.object as? String else { return }
                MainActor.assumeIsolated { run(command, panel: panel, store: store) }
            }
        }

        private static func run(_ command: String, panel: PanelController, store: StoreModel) {
            let parts = command.split(separator: ":", maxSplits: 1).map(String.init)
            let argument = parts.count > 1 ? parts[1] : ""
            switch parts[0] {
            case "show": panel.show()
            case "hide": panel.hide()
            case "toggle": panel.toggle()
            case "type": argument.forEach { press(characters: String($0), code: 0, in: panel.panel) }
            case "key":
                let codes: [String: UInt16] = ["up": 126, "down": 125, "escape": 53]
                if let code = codes[argument] { press(characters: "", code: code, in: panel.panel) }
            case "appearance":
                NSApplication.shared.appearance = NSAppearance(named: argument == "dark" ? .darkAqua : .aqua)
            case "snapshot": snapshot(panel.panel, to: argument)
            case "state":
                let state: [String: Any] = [
                    "visible": panel.panel.isVisible, "key": panel.panel.isKeyWindow,
                    "query": store.query, "entries": store.entries.count,
                    "hits": store.hits.map(\.entry.path), "selection": store.selection,
                    "frame": NSStringFromRect(panel.panel.frame),
                ]
                try? JSONSerialization.data(withJSONObject: state, options: [.prettyPrinted, .sortedKeys])
                    .write(to: URL(fileURLWithPath: argument))
            default: break
            }
        }

        private static func press(characters: String, code: UInt16, in window: NSWindow) {
            guard
                let event = NSEvent.keyEvent(
                    with: .keyDown, location: .zero, modifierFlags: [], timestamp: ProcessInfo.processInfo.systemUptime,
                    windowNumber: window.windowNumber, context: nil, characters: characters,
                    charactersIgnoringModifiers: characters, isARepeat: false, keyCode: code)
            else { return }
            window.sendEvent(event)
        }

        private static func snapshot(_ window: NSWindow, to path: String) {
            guard let view = window.contentView, let image = view.bitmapImageRepForCachingDisplay(in: view.bounds)
            else { return }
            view.cacheDisplay(in: view.bounds, to: image)
            try? image.representation(using: .png, properties: [:])?.write(to: URL(fileURLWithPath: path))
        }
    }
#endif
