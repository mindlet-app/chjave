import Foundation
import Observation

/// A secret shown in clear, for a time. It hides by itself; the model that
/// holds it hides it too when the window loses the keyboard or locks.
@MainActor
@Observable
public final class Reveal {
    /// Until when it shows. Nil while hidden.
    public private(set) var until: Date?
    @ObservationIgnored private var masking: Task<Void, Never>?

    public init() {}

    public var isOn: Bool { until != nil }

    /// Shows for `lifetime` seconds, or hides what was shown.
    public func toggle(for lifetime: TimeInterval) {
        guard !isOn else { return hide() }
        until = .now.addingTimeInterval(lifetime)
        masking = Task { [weak self] in
            try? await Task.sleep(for: .seconds(lifetime))
            guard !Task.isCancelled else { return }
            self?.until = nil
        }
    }

    public func hide() {
        masking?.cancel()
        masking = nil
        if isOn { until = nil }
    }
}
