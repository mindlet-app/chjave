#if DEBUG
    import AppKit

    /// Lets a script drive the app and look at it. Debug builds only: this
    /// file is not compiled into a release.
    ///
    /// A command is a distributed notification named `app.mindlet.chjave.debug`
    /// whose object is a line of text:
    ///
    ///     show | hide | toggle          the search panel
    ///     type:git                      real key presses, to the key window
    ///     key:down                      also up, escape, return, cmd-return, cmd-<letter>
    ///     do:menu                       an action registered by name
    ///     appearance:dark               also light
    ///     snapshot:panel:/a/b.png       draws a registered window into an image
    ///     state:/a/b.json               writes what the models hold
    @MainActor
    enum DebugDriver {
        /// Windows that can be drawn, by name. Controllers add theirs.
        static var windows: [String: NSWindow] = [:]
        /// Actions that can be run, by name.
        static var actions: [String: () -> Void] = [:]
        /// Extra facts for `state`, by name.
        static var facts: [String: () -> Any] = [:]

        private static var observer: NSObjectProtocol?

        static func start(panel: PanelController, toast: ToastController?, manager: ManagerWindowController, services: Services) {
            windows["panel"] = panel.panel
            windows["toast"] = toast?.panel
            actions["manager"] = { manager.show() }
            actions["manager-new"] = { manager.show(newEntry: true) }
            actions["lock"] = { services.lock.lock() }
            actions["sync"] = { Task { await services.vault.synchronize() } }
            facts["panel"] = {
                [
                    "visible": panel.panel.isVisible, "key": panel.panel.isKeyWindow,
                    "query": panel.model.query, "hits": panel.model.hits.map(\.entry.path),
                    "selection": panel.model.selection, "working": panel.model.isWorking,
                    "failure": panel.model.failure.map { String(localized: $0.title) } ?? "",
                ]
            }
            facts["vault"] = {
                [
                    "store": services.vault.storePath, "entries": services.vault.entries.count,
                    "failure": services.vault.failure.map { "\($0)" } ?? "",
                    "sync": "\(services.vault.syncBadge)", "locked": services.lock.isLocked,
                ]
            }
            facts["clipboard"] = {
                // The content is only reported for the private test clipboard.
                let isPrivate = ProcessInfo.processInfo.environment["CHJAVE_PRIVATE_CLIPBOARD"] == "1"
                let pasteboard = NSPasteboard(name: .init("app.mindlet.chjave.debug"))
                return [
                    "banner": services.clipboard.banner.map { "\($0)" } ?? "",
                    "content": isPrivate ? (pasteboard.string(forType: .string) ?? "") : "<not reported>",
                    "types": isPrivate ? (pasteboard.types ?? []).map(\.rawValue) : [],
                ]
            }

            observer = DistributedNotificationCenter.default().addObserver(
                forName: Notification.Name("app.mindlet.chjave.debug"), object: nil, queue: .main
            ) { notification in
                guard let command = notification.object as? String else { return }
                MainActor.assumeIsolated { run(command, panel: panel) }
            }
        }

        private static func run(_ command: String, panel: PanelController) {
            let parts = command.split(separator: ":", maxSplits: 1).map(String.init)
            let argument = parts.count > 1 ? parts[1] : ""
            switch parts[0] {
            case "show": panel.show()
            case "hide": panel.hide()
            case "toggle": panel.toggle()
            case "type": argument.forEach { press(String($0)) }
            case "key": pressNamed(argument)
            case "do": actions[argument]?()
            case "appearance":
                NSApplication.shared.appearance = NSAppearance(named: argument == "dark" ? .darkAqua : .aqua)
            case "snapshot":
                let target = argument.split(separator: ":", maxSplits: 1).map(String.init)
                if target.count == 2, let window = windows[target[0]] { snapshot(window, to: target[1]) }
            case "state":
                let state = facts.mapValues { $0() }
                try? JSONSerialization.data(withJSONObject: state, options: [.prettyPrinted, .sortedKeys])
                    .write(to: URL(fileURLWithPath: argument))
            default: break
            }
        }

        private static func pressNamed(_ name: String) {
            let special: [String: UnicodeScalar] = [
                "up": UnicodeScalar(NSUpArrowFunctionKey)!, "down": UnicodeScalar(NSDownArrowFunctionKey)!,
                "escape": "\u{1b}", "return": "\r", "tab": "\t", "delete": UnicodeScalar(NSDeleteCharacter)!,
            ]
            var flags: NSEvent.ModifierFlags = []
            var key = name
            for (prefix, flag) in [("cmd-", NSEvent.ModifierFlags.command), ("shift-", .shift), ("alt-", .option)]
            where key.hasPrefix(prefix) {
                flags.insert(flag)
                key.removeFirst(prefix.count)
            }
            press(special[key].map { String($0) } ?? key, flags: flags)
        }

        /// Sends a key press to the window that has the keyboard, as the
        /// system would.
        private static func press(_ characters: String, flags: NSEvent.ModifierFlags = []) {
            guard let window = NSApplication.shared.keyWindow ?? windows["panel"],
                let event = NSEvent.keyEvent(
                    with: .keyDown, location: .zero, modifierFlags: flags,
                    timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber, context: nil,
                    characters: characters, charactersIgnoringModifiers: characters, isARepeat: false, keyCode: 0)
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
