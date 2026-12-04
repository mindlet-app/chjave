import AppKit
import Carbon.HIToolbox

/// A keyboard shortcut that works from any app.
///
/// macOS has one API that does this without asking for the Accessibility
/// permission and that keeps the key press from reaching the app in front:
/// `RegisterEventHotKey`, from Carbon. It is old and written in C, so this
/// class wraps it once and the rest of the app never sees it.
///
/// The shortcut stays registered for as long as the app runs.
@MainActor
final class GlobalHotKey {
    private let action: () -> Void
    private var hotKey: EventHotKeyRef?
    private var handler: EventHandlerRef?

    /// - Parameters:
    ///   - key: a virtual key code, such as `kVK_Space`.
    ///   - modifiers: Carbon modifiers, such as `optionKey`.
    ///   - action: what to do when the shortcut is pressed.
    /// Returns nil if the system refuses the shortcut.
    init?(key: Int, modifiers: Int, action: @escaping () -> Void) {
        self.action = action

        // 1. Ask to be called when any of our hot keys is pressed. A C
        //    callback cannot capture `self`, so it travels as a raw pointer.
        var pressed = EventTypeSpec(eventClass: OSType(kEventClassKeyboard), eventKind: UInt32(kEventHotKeyPressed))
        let me = Unmanaged.passUnretained(self).toOpaque()
        let installed = InstallEventHandler(
            GetApplicationEventTarget(),
            { _, _, context in
                guard let context else { return OSStatus(eventNotHandledErr) }
                // Carbon calls back on the main thread.
                MainActor.assumeIsolated {
                    Unmanaged<GlobalHotKey>.fromOpaque(context).takeUnretainedValue().action()
                }
                return noErr
            }, 1, &pressed, me, &handler)
        guard installed == noErr else { return nil }

        // 2. Register the shortcut itself. The identifier is ours: "CHJV".
        let identifier = EventHotKeyID(signature: 0x4348_4A56, id: 1)
        let registered = RegisterEventHotKey(
            UInt32(key), UInt32(modifiers), identifier, GetApplicationEventTarget(), 0, &hotKey)
        guard registered == noErr else { return nil }
    }
}
