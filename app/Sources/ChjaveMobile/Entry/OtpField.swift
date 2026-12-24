import ChjaveCore
import SwiftUI

/// The 2FA code, large enough to read from afar, and the time it has left.
struct OtpField: View {
    @Environment(VaultModel.self) private var vault
    let uri: String
    let path: String

    var body: some View {
        TimelineView(.periodic(from: .now, by: 1)) { context in
            let code = try? otpCode(uri: uri, unixSeconds: UInt64(max(0, context.date.timeIntervalSince1970)))
            VStack(alignment: .leading, spacing: 0) {
                HStack(alignment: .center) {
                    VStack(alignment: .leading, spacing: 6) {
                        HStack {
                            SystemLabel("2FA code")
                            Spacer()
                            if let code {
                                SystemLabel("Expires in \(code.remaining) s", color: code.remaining <= 5 ? .warning : .secondaryInk)
                            }
                        }
                        Text(verbatim: code.map { Self.spaced($0.code) } ?? "— — —")
                            .font(.mono(34, weight: .regular, relativeTo: .largeTitle))
                            .foregroundStyle(.ink)
                            .monospacedDigit()
                            .contentTransition(.numericText())
                            .accessibilityLabel(Text(code?.code ?? ""))
                        if let code {
                            ProgressBar(fraction: Double(code.remaining) / Double(max(code.period, 1)))
                                .padding(.top, 6)
                        }
                    }
                    Spacer(minLength: 8)
                    if let code {
                        IconButton(icon: .Icons.copy, label: "Copy the 2FA code", bordered: false) {
                            vault.copy(code.code, as: .code, of: path)
                        }
                    }
                }
                .padding(.horizontal, 20)
                .padding(.vertical, 14)
                Rule()
            }
        }
    }

    /// "482913" → "482 913".
    static func spaced(_ code: String) -> String {
        guard code.count == 6 || code.count == 8 else { return code }
        let middle = code.index(code.startIndex, offsetBy: code.count / 2)
        return "\(code[..<middle]) \(code[middle...])"
    }
}
