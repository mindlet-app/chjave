import Foundation

extension String {
    /// Without the spaces around it. Nil when nothing else was there.
    public var nonBlank: String? {
        let trimmed = trimmingCharacters(in: .whitespacesAndNewlines)
        return trimmed.isEmpty ? nil : trimmed
    }
}

extension Date {
    /// As the core counts time.
    public var unixSeconds: UInt64 { UInt64(max(0, timeIntervalSince1970)) }

    public init(unixSeconds: UInt64) { self.init(timeIntervalSince1970: TimeInterval(unixSeconds)) }
}
