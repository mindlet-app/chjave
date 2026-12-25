import ChjaveKit
import SwiftUI

/// The sync state in a few words: the same ones in the sidebar and on the
/// locked screen.
@MainActor
struct SyncSummary {
    let badge: SyncBadge
    /// Unix time of the last exchange with the remote.
    let lastSync: UInt64?

    var title: LocalizedStringResource {
        switch badge {
        case .upToDate: .syncUpToDate
        case .toSend(let count): .syncToSend(count: count)
        case .syncing: .syncSyncing
        case .offline: .syncOffline
        case .conflict: .syncConflict
        case .failed: .syncFailed
        case .localOnly: .sidebarSyncThisMac
        }
    }

    /// The second line: since when, or how much is waiting.
    var detail: LocalizedStringResource? {
        let last = lastSync.map { Formats.ago($0) }
        switch badge {
        // A store just copied from its remote is up to date without a date to show: say nothing then.
        case .upToDate: return last.map { .sidebarSyncWhen(when: $0) }
        case .toSend: return last.map { .sidebarSyncSent(when: $0) } ?? .sidebarSyncNever
        case .offline(let waiting): return waiting > 0 ? .syncToSend(count: waiting) : .sidebarSyncNothingToSend
        case .localOnly: return .sidebarSyncNoRemote
        case .syncing, .conflict, .failed: return nil
        }
    }
}

/// The 8 point square of the sync state. Full ink: up to date. Hollow:
/// something waits, or nothing can leave. Orange: offline. Red: it needs you.
struct SyncDot: View {
    let badge: SyncBadge

    var body: some View {
        Group {
            switch badge {
            case .upToDate: Rectangle().fill(Color.ink)
            case .syncing: Rectangle().fill(Color.highlight).border(Color.ink, width: 1)
            case .toSend, .localOnly: Rectangle().fill(Color.clear).border(Color.ink, width: 1)
            case .offline: Rectangle().fill(Color.warning)
            case .conflict, .failed: Rectangle().fill(Color.danger)
            }
        }
        .frame(width: 8, height: 8)
        .accessibilityHidden(true)
    }
}
