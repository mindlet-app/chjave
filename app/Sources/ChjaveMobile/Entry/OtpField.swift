import ChjaveCore
import ChjaveKit
import SwiftUI

/// The 2FA code, large enough to read from afar, and the time it has left.
struct OtpField: View {
    @Environment(PhoneVault.self) private var vault
    let uri: String
    let path: String

    var body: some View {
        TimelineView(.periodic(from: .now, by: 1)) { context in
            let code = OtpCode.from(uri, at: context.date)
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
                        Text(verbatim: code?.spaced ?? "— — —")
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
                        IconButton(icon: .Icons.copy, label: "Copy the 2FA code") {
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
}
