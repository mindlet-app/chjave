import ChjaveCore
import ChjaveKit
import SwiftUI

/// Where the whole vault stands, in the top bar: "up to date · 2 min ago",
/// with the 8 point square of the Mac. Never leaves the screen.
struct SyncState: View {
    @Environment(PhoneVault.self) private var vault

    var body: some View {
        SyncLabel(badge: vault.syncBadge, lastSync: vault.syncStatus?.lastSync)
    }
}

/// The same for one space: each has its own repository, and its own state.
struct SpaceState: View {
    @Environment(PhoneVault.self) private var vault
    let space: String

    var body: some View {
        SyncLabel(badge: vault.badge(of: space), lastSync: vault.status(of: space)?.lastSync)
    }
}

private struct SyncLabel: View {
    let badge: SyncBadge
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
                TimelineView(.periodic(from: .now, by: 30)) { _ in
                    // Without the age where there is no room for it.
                    ViewThatFits(in: .horizontal) {
                        SystemLabel("Up to date · \(Date(unixSeconds: lastSync), format: .relative(presentation: .named, unitsStyle: .abbreviated))")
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

    private var fill: Color {
        switch badge {
        case .syncing, .offline, .localOnly: .clear
        case .failed, .conflict: .danger
        case .toSend, .upToDate: .ink
        }
    }
}
