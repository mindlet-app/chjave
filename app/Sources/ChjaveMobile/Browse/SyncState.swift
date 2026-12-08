import ChjaveCore
import SwiftUI

/// Where the store stands, in the top bar: "up to date · 2 min ago", with
/// the 8 point square of the Mac. Never leaves the screen.
struct SyncState: View {
    @Environment(VaultModel.self) private var vault

    var body: some View {
        HStack(spacing: 6) {
            label
            Rectangle()
                .fill(fill)
                .frame(width: 8, height: 8)
                .border(Color.ink, width: 1)
                .accessibilityHidden(true)
        }
        .accessibilityElement(children: .combine)
    }

    @ViewBuilder
    private var label: some View {
        switch vault.syncActivity {
        case .syncing:
            SystemLabel("Syncing")
        case .failed(.Offline):
            SystemLabel("Offline")
        case .failed(.Conflict):
            SystemLabel("Conflict", color: .warning)
        case .failed:
            SystemLabel("Not synced", color: .danger)
        case .idle:
            if let status = vault.syncStatus, status.ahead > 0 {
                SystemLabel("\(status.ahead) to send")
            } else if let last = vault.syncStatus?.lastSync {
                TimelineView(.periodic(from: .now, by: 30)) { _ in
                    SystemLabel("Up to date · \(Date(timeIntervalSince1970: Double(last)), format: .relative(presentation: .named, unitsStyle: .abbreviated))")
                }
            } else {
                SystemLabel("Up to date")
            }
        }
    }

    private var fill: Color {
        switch vault.syncActivity {
        case .syncing: .clear
        case .failed(.Offline): .clear
        case .failed: .danger
        case .idle: .ink
        }
    }
}
