import ChjaveCore
import Foundation

extension OtpCode {
    /// The code an `otpauth://` address gives at `date`. Nil when there is no
    /// address, or it is not valid.
    public static func from(_ address: String?, at date: Date = .now) -> OtpCode? {
        address?.nonBlank.flatMap { try? otpCode(uri: $0, unixSeconds: date.unixSeconds) }
    }

    /// In two halves, easier to read and type: "482 913".
    public var spaced: String {
        guard code.count >= 6 else { return code }
        let half = code.count / 2
        return code.prefix(half) + " " + code.suffix(code.count - half)
    }
}

extension SecretData {
    /// The two-factor code of this entry at `date`. Throws what is wrong with
    /// it: none was set up, or its address is not valid.
    public func oneTimeCode(at date: Date = .now) throws -> OtpCode {
        guard let address = otpUri?.nonBlank else { throw VaultError.NoOtp }
        return try otpCode(uri: address, unixSeconds: date.unixSeconds)
    }
}
