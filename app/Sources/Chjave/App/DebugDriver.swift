#if DEBUG
    import AppKit
    import ChjaveCore
    import ChjaveKit
    import ChjaveNotices

    /// Lets a script drive the app and look at it. Debug builds only: this
    /// file is not compiled into a release.
    ///
    /// A command is a distributed notification named `app.mindlet.chjave.debug`
    /// whose object is a line of text. With `CHJAVE_DEBUG_CHANNEL=ada`, the
    /// app answers to `app.mindlet.chjave.debug.ada` alone: two copies can
    /// be driven at once.
    ///
    ///     show | hide | toggle          the search panel
    ///     type:git                      real key presses, to the key window
    ///     key:down                      also up, escape, return, tab, cmd-return, cmd-<letter>, ctrl-tab
    ///     do:menu                       an action registered by name
    ///     select:perso/github           a command registered by name, with its argument
    ///     form-path:perso/forum         the name field of the entry being edited
    ///     island:plain                  the island as on a screen without a notch; also notch
    ///     keyboard:azerty               the layout fake key presses come from; also qwerty
    ///     appearance:dark               also light
    ///     snapshot:panel:/a/b.png       draws a registered window into an image
    ///     point:menu:100,42             puts a pretend pointer in a window, from its top left; "out" to leave
    ///     sweep:menu:/a/b.json          moves a pretend pointer down a window, and writes how
    ///                                   long the main thread worked for each step
    ///     time:/a/b.txt:key:down        runs any command, and adds to a file how long the main
    ///                                   thread worked until the windows were drawn again
    ///     state:/a/b.json               writes what the models hold
    @MainActor
    enum DebugDriver {
        /// Windows that can be drawn, by name. Controllers add theirs.
        static var windows: [String: NSWindow] = [:]
        /// Actions that can be run, by name.
        static var actions: [String: () -> Void] = [:]
        /// Commands that take an argument, by name: `select:perso/github`.
        static var commands: [String: (String) -> Void] = [:]
        /// Extra facts for `state`, by name.
        static var facts: [String: () -> Any] = [:]

        /// The notices of an automated check: "notice-click:perso/github"
        /// acts as a click, "notice-answer:denied" as a refusal by macOS.
        static func register(_ center: RecordingNoticeCenter) {
            commands["notice-click"] = { center.onOpen?($0) }
            commands["notice-answer"] = {
                center.answer = $0 == "denied" ? .denied : .granted
                if center.current != .notAsked { center.change(to: center.answer) }
            }
            facts["notices"] = {
                ["asked": center.timesAsked, "posted": center.posted.map { [$0.title, $0.body, $0.target ?? ""] }]
            }
        }

        private static var observer: NSObjectProtocol?

        /// What this copy of the app listens to. Its test pasteboard too.
        nonisolated static let channel: String = {
            let own = ProcessInfo.processInfo.environment["CHJAVE_DEBUG_CHANNEL"]
            return "app.mindlet.chjave.debug" + (own.map { "." + $0 } ?? "")
        }()

        static func start(panel: PanelController, island: IslandController?, manager: ManagerWindowController, services: Services) {
            windows["panel"] = panel.panel
            windows["island"] = island?.panel
            // "island:plain" acts as if the screen had no notch; "island:notch" goes back.
            commands["island"] = { island?.ignoresNotch = $0 == "plain" }
            actions["manager"] = { manager.show() }
            actions["manager-new"] = { manager.show(newEntry: true) }
            actions["lock"] = { services.lock.lock() }
            actions["clear"] = { services.clipboard.clearIfOurs() }
            actions["island-click"] = { island?.clicked() }
            actions["island-conflict"] = {
                island?.announce(IslandController.notice(for: .conflict, waiting: 0)!, evenInFront: true)
            }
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
                    "store": defaultStorePath(), "entries": services.vault.entries.count,
                    "failure": services.vault.failure.map { "\($0)" } ?? "",
                    "sync": "\(services.vault.syncBadge)", "locked": services.lock.isLocked,
                ]
            }
            actions["notice-on"] = { Task { await services.notices.set(.expiry, on: true) } }
            actions["notice-off"] = { Task { await services.notices.set(.expiry, on: false) } }
            facts["expiry"] = {
                [
                    "due": services.expiry.due.map(\.entry.path), "pressing": services.expiry.isPressing,
                    "summary": services.expiry.summary.map { String(localized: $0) } ?? "",
                    "on": services.notices.isOn(.expiry), "blocked": services.notices.isBlocked,
                ]
            }
            facts["lock"] = {
                ["locked": services.lock.isLocked, "askedWhileInFront": services.lock.askedWhileInFront]
            }
            facts["app"] = {
                // Whether macOS made Chjave the app in front, and whether it
                // has a Dock icon (policy 0) or none (policy 1).
                [
                    "active": NSApplication.shared.isActive,
                    "policy": NSApplication.shared.activationPolicy().rawValue,
                    "frontmost": NSWorkspace.shared.frontmostApplication?.localizedName ?? "",
                ]
            }
            facts["island"] = {
                [
                    "visible": island?.panel.isVisible ?? false, "phase": island.map { "\($0.state.phase)" } ?? "",
                    "notch": island?.state.hasNotch ?? false, "notice": island?.state.notice?.title ?? "",
                    "hovered": island?.state.isHovered ?? false, "clickThrough": island?.panel.ignoresMouseEvents ?? true,
                    "frame": island.map { NSStringFromRect($0.panel.frame) } ?? "",
                ]
            }
            facts["clipboard"] = {
                // The content is only reported for the private test clipboard.
                let isPrivate = ProcessInfo.processInfo.environment["CHJAVE_PRIVATE_CLIPBOARD"] == "1"
                let pasteboard = NSPasteboard(name: .init(channel))
                return [
                    "banner": services.clipboard.banner.map { "\($0)" } ?? "",
                    "content": isPrivate ? (pasteboard.string(forType: .string) ?? "") : "<not reported>",
                    "types": isPrivate ? (pasteboard.types ?? []).map(\.rawValue) : [],
                ]
            }

            observer = DistributedNotificationCenter.default().addObserver(
                forName: Notification.Name(channel), object: nil, queue: .main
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
            case "keyboard": isAzerty = argument == "azerty"
            case "appearance":
                NSApplication.shared.appearance = NSAppearance(named: argument == "dark" ? .darkAqua : .aqua)
            case "snapshot":
                let target = argument.split(separator: ":", maxSplits: 1).map(String.init)
                // "manager+bar" also draws the title bar.
                let name = target[0].replacingOccurrences(of: "+bar", with: "")
                if target.count == 2, let window = windows[name] {
                    snapshot(window, to: target[1], withTitleBar: name != target[0])
                }
            case "point":
                let target = argument.split(separator: ":", maxSplits: 1).map(String.init)
                guard target.count == 2, let window = windows[target[0]] else { return }
                let numbers = target[1].split(separator: ",").compactMap { Double($0) }
                point(in: window, at: numbers.count == 2 ? CGPoint(x: numbers[0], y: numbers[1]) : nil)
            case "sweep":
                let target = argument.split(separator: ":", maxSplits: 1).map(String.init)
                if target.count == 2, let window = windows[target[0]] { sweep(window, to: target[1]) }
            case "time":
                let target = argument.split(separator: ":", maxSplits: 1).map(String.init)
                guard target.count == 2 else { return }
                let took = busy { run(target[1], panel: panel) }
                let line = String(format: "%7.2f ms  ", took) + target[1] + "\n"
                if let file = FileHandle(forWritingAtPath: target[0]) {
                    file.seekToEndOfFile()
                    file.write(Data(line.utf8))
                } else {
                    try? line.write(toFile: target[0], atomically: true, encoding: .utf8)
                }
            case "state":
                let state = facts.mapValues { $0() }
                try? JSONSerialization.data(withJSONObject: state, options: [.prettyPrinted, .sortedKeys])
                    .write(to: URL(fileURLWithPath: argument))
            default: commands[parts[0]]?(argument)
            }
        }

        private static func pressNamed(_ name: String) {
            let special: [String: UnicodeScalar] = [
                "up": UnicodeScalar(NSUpArrowFunctionKey)!, "down": UnicodeScalar(NSDownArrowFunctionKey)!,
                "left": UnicodeScalar(NSLeftArrowFunctionKey)!, "right": UnicodeScalar(NSRightArrowFunctionKey)!,
                "escape": "\u{1b}", "return": "\r", "tab": "\t", "delete": UnicodeScalar(NSDeleteCharacter)!, "space": " ",
            ]
            var flags: NSEvent.ModifierFlags = []
            var key = name
            for (prefix, flag) in [
                ("cmd-", NSEvent.ModifierFlags.command), ("shift-", .shift), ("alt-", .option), ("ctrl-", .control),
            ]
            where key.hasPrefix(prefix) {
                flags.insert(flag)
                key.removeFirst(prefix.count)
            }
            press(special[key].map { String($0) } ?? key, flags: flags)
        }

        /// The keyboard the fake key presses come from. On a French one the
        /// digit row types "&é\"'(§è!çà" unless Shift is held.
        static var isAzerty = false

        /// Where each key sits: its position code on the keyboard, by the
        /// character it types on a US layout.
        private static let keyCodes: [Character: UInt16] = [
            "a": 0, "s": 1, "d": 2, "f": 3, "h": 4, "g": 5, "z": 6, "x": 7, "c": 8, "v": 9, "b": 11, "q": 12,
            "w": 13, "e": 14, "r": 15, "y": 16, "t": 17, "1": 18, "2": 19, "3": 20, "4": 21, "6": 22, "5": 23,
            "=": 24, "9": 25, "7": 26, "-": 27, "8": 28, "0": 29, "o": 31, "u": 32, "i": 34, "p": 35, "l": 37,
            "j": 38, "k": 40, "n": 45, "m": 46, "\r": 36, "\t": 48, "\u{1b}": 53, " ": 49,
        ]

        /// Sends a key press the way the system does: through the
        /// application, which offers it as a shortcut before any window
        /// sees it as a key.
        private static func press(_ characters: String, flags: NSEvent.ModifierFlags = []) {
            // A script cannot bring the app to the front: without a key window,
            // the main window gets the keys when it is open, else the panel.
            let open = windows["manager"].flatMap { $0.isVisible ? $0 : nil }
            let code = characters.first.flatMap { keyCodes[$0] } ?? 0xFF
            var typed = characters
            if isAzerty, !flags.contains(.shift), let digit = characters.first?.wholeNumberValue {
                typed = String(Array("à&é\"'(§è!ç")[digit])
            }
            guard let window = NSApplication.shared.keyWindow ?? open ?? windows["panel"],
                let event = NSEvent.keyEvent(
                    with: .keyDown, location: .zero, modifierFlags: flags,
                    timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber, context: nil,
                    characters: typed, charactersIgnoringModifiers: typed, isARepeat: false, keyCode: code)
            else { return }
            NSApplication.shared.sendEvent(event)
        }

        /// How long the main thread works for `action`, in milliseconds:
        /// what it does itself, then what it leaves to be drawn.
        private static func busy(_ action: () -> Void) -> Double {
            let time = ContinuousClock().measure {
                action()
                while CFRunLoopRunInMode(.defaultMode, 0, true) == .handledSource {}
                NSApplication.shared.windows.filter(\.isVisible).forEach { $0.displayIfNeeded() }
                CATransaction.flush()
            }
            return time / .milliseconds(1)
        }

        /// Tells `window` where the pointer is, as the window server does. Nil
        /// when it left.
        private static func point(in window: NSWindow, at point: CGPoint?) {
            guard let view = window.contentView, let area = view.trackingAreas.first else { return }
            let location = point.map { NSPoint(x: $0.x, y: view.bounds.height - $0.y) } ?? NSPoint(x: -10, y: -10)
            func cross(_ type: NSEvent.EventType) -> NSEvent? {
                NSEvent.enterExitEvent(
                    with: type, location: location, modifierFlags: [], timestamp: ProcessInfo.processInfo.systemUptime,
                    windowNumber: window.windowNumber, context: nil, eventNumber: 0,
                    trackingNumber: Int(bitPattern: ObjectIdentifier(area)), userData: nil)
            }
            guard point != nil else { return cross(.mouseExited).map(view.mouseExited) ?? () }
            cross(.mouseEntered).map(view.mouseEntered)
            NSEvent.mouseEvent(
                with: .mouseMoved, location: location, modifierFlags: [], timestamp: ProcessInfo.processInfo.systemUptime,
                windowNumber: window.windowNumber, context: nil, eventNumber: 0, clickCount: 0, pressure: 0
            ).map(view.mouseMoved)
        }

        /// Goes down `window` 3 points at a time, twice, as a hand does over a
        /// menu. A step is done once the window is drawn again.
        private static func sweep(_ window: NSWindow, to path: String) {
            guard let size = window.contentView?.bounds.size else { return }
            let steps = (0..<2).flatMap { _ in
                stride(from: 1, to: size.height, by: 3).map { y in
                    busy { point(in: window, at: CGPoint(x: size.width / 2, y: y)) }
                }
            }
            let sorted = steps.sorted()
            let result: [String: Any] = [
                "steps": steps.count, "total": steps.reduce(0, +), "median": sorted[sorted.count / 2],
                "p95": sorted[sorted.count * 95 / 100], "worst": sorted.last ?? 0,
                "overFrame": steps.count { $0 > 8.3 }, "each": steps.map { ($0 * 100).rounded() / 100 },
            ]
            try? JSONSerialization.data(withJSONObject: result, options: [.sortedKeys]).write(to: URL(fileURLWithPath: path))
        }

        private static func snapshot(_ window: NSWindow, to path: String, withTitleBar: Bool = false) {
            guard let view = withTitleBar ? window.contentView?.superview : window.contentView,
                let image = view.bitmapImageRepForCachingDisplay(in: view.bounds)
            else { return }
            view.cacheDisplay(in: view.bounds, to: image)
            try? image.representation(using: .png, properties: [:])?.write(to: URL(fileURLWithPath: path))
        }
    }
#endif
