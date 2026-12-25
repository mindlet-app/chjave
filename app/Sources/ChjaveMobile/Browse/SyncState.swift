import ChjaveCore
import ChjaveKit
import SwiftUI

/// Where the vault stands, or one of its spaces: each has its own repository.
/// "Up to date · 2 min ago", with the 8 point square of the Mac.
struct SyncState: View {
    @Environment(PhoneVault.self) private var vault
    /// Without it, the whole vault.
    var space: String?
    /// How long ago, in a list. The top bar has no room for it.
    var showsAge = false

    var body: some View {
        if let space {
            SyncLabel(badge: vault.badge(of: space), lastSync: showsAge ? vault.status(of: space)?.lastSync : nil)
        } else {
            SyncLabel(badge: vault.syncBadge, lastSync: showsAge ? vault.syncStatus?.lastSync : nil)
        }
    }
}

private struct SyncLabel: View {
    let badge: SyncBadge
    /// None when it is not to be said.
    let lastSync: UInt64?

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
        switch badge {
        case .syncing:
            SystemLabel("Syncing")
        case .offline:
            SystemLabel("Offline")
        case .conflict:
            SystemLabel("Conflict", color: .warning)
        case .failed:
            SystemLabel("Not synced", color: .danger)
        case .toSend(let count):
            SystemLabel("\(count) to send")
        case .upToDate:
            if let lastSync {
                TimelineView(.periodic(from: .now, by: 30)) { context in
                    // Without the age where there is no room for it.
                    ViewThatFits(in: .horizontal) {
                        SystemLabel("Up to date · \(age(of: lastSync, at: context.date), format: .relative(presentation: .named, unitsStyle: .abbreviated))")
                            .fixedSize()
                        SystemLabel("Up to date")
                    }
                }
            } else {
                SystemLabel("Up to date")
            }
        case .localOnly:
            // Only until the store was read: here it always comes from a
            // repository.
            EmptyView()
        }
    }

    /// Within a minute it is "now": the seconds would not count on screen.
    private func age(of lastSync: UInt64, at now: Date) -> Date {
        let date = Date(unixSeconds: lastSync)
        return now.timeIntervalSince(date) < 60 ? .now : date
    }

    private var fill: Color {
        switch badge {
        case .syncing, .offline, .localOnly: .clear
        case .failed, .conflict: .danger
        case .toSend, .upToDate: .ink
        }
    }
}
