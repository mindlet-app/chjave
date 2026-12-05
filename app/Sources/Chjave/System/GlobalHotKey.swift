import AppKit
import Carbon.HIToolbox

/// A keyboard shortcut that works from any app.
///
/// macOS has one API that does this without asking for the Accessibility
/// permission and that keeps the key press from reaching the app in front:
/// `RegisterEventHotKey`, from Carbon. It is old and written in C, so this
/// class wraps it once and the rest of the app never sees it.
///
/// The shortcut stays registered until `unregister`, or for as long as the
/// app runs.
@MainActor
final class GlobalHotKey {
    private let action: () -> Void
    /// Tells this shortcut from another one of ours: while the person
    /// changes it, the old and the new exist side by side for a moment.
    private let id: UInt32
    private var hotKey: EventHotKeyRef?
    private var handler: EventHandlerRef?

    private static var lastID: UInt32 = 0

    /// - Parameters:
    ///   - key: a virtual key code, such as `kVK_Space`.
    ///   - modifiers: Carbon modifiers, such as `optionKey`.
    ///   - action: what to do when the shortcut is pressed.
    /// Returns nil if the system refuses the shortcut.
    init?(key: Int, modifiers: Int, action: @escaping () -> Void) {
        self.action = action
        Self.lastID += 1
        id = Self.lastID

        // 1. Ask to be called when any of our hot keys is pressed. A C
        //    callback cannot capture `self`, so it travels as a raw pointer.
        var pressed = EventTypeSpec(eventClass: OSType(kEventClassKeyboard), eventKind: UInt32(kEventHotKeyPressed))
        let me = Unmanaged.passUnretained(self).toOpaque()
        let installed = InstallEventHandler(
            GetApplicationEventTarget(),
            { _, event, context in
                guard let context, let event else { return OSStatus(eventNotHandledErr) }
                var which = EventHotKeyID()
                let read = GetEventParameter(
                    event, EventParamName(kEventParamDirectObject), EventParamType(typeEventHotKeyID), nil,
                    MemoryLayout<EventHotKeyID>.size, nil, &which)
                guard read == noErr else { return OSStatus(eventNotHandledErr) }
                // Carbon calls back on the main thread.
                let isMine = MainActor.assumeIsolated {
                    let me = Unmanaged<GlobalHotKey>.fromOpaque(context).takeUnretainedValue()
                    guard me.id == which.id else { return false }
                    me.action()
                    return true
                }
                return isMine ? noErr : OSStatus(eventNotHandledErr)
            }, 1, &pressed, me, &handler)
        guard installed == noErr else { return nil }

        // 2. Register the shortcut itself. The signature is ours: "CHJV".
        let identifier = EventHotKeyID(signature: 0x4348_4A56, id: id)
        let registered = RegisterEventHotKey(
            UInt32(key), UInt32(modifiers), identifier, GetApplicationEventTarget(), 0, &hotKey)
        guard registered == noErr else {
            unregister()
            return nil
        }
    }

    /// Gives the shortcut back to the system. The callback goes too: it
    /// holds a pointer to this object, which may not outlive it.
    func unregister() {
        if let hotKey { UnregisterEventHotKey(hotKey) }
        if let handler { RemoveEventHandler(handler) }
        hotKey = nil
        handler = nil
    }

    /// True when macOS itself uses this combination (Spotlight, the input
    /// menu…). Registering it would succeed, and the key press would never
    /// arrive: the system reads its own shortcuts first.
    static func isUsedBySystem(key: Int, modifiers: Int) -> Bool {
        var list: Unmanaged<CFArray>?
        guard CopySymbolicHotKeys(&list) == noErr, let entries = list?.takeRetainedValue() as? [[String: Any]] else {
            return false
        }
        return entries.contains { entry in
            entry[kHISymbolicHotKeyEnabled as String] as? Bool == true
                && entry[kHISymbolicHotKeyCode as String] as? Int == key
                && entry[kHISymbolicHotKeyModifiers as String] as? Int == modifiers
        }
    }
}
