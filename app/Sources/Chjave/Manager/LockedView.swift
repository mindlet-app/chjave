import ChjaveKit
import SwiftUI

/// The window while Chjave is locked: no list, no name, nothing to read.
/// One action: unlock.
struct LockedView: View {
    let model: ManagerModel

    private var lock: LockModel { model.services.lock }

    private var detail: LocalizedStringResource {
        let settings = model.services.settings
        let delay = Formats.duration(settings.idleLimit)
        return settings.locksOnSleep ? .lockedDetail(delay: delay) : .lockedDetailNoSleep(delay: delay)
    }

    var body: some View {
        VStack(spacing: 0) {
            VStack(alignment: .leading, spacing: 8) {
                Icon(.Icons.lock, size: 24).foregroundStyle(Color.ink).padding(.bottom, 12)
                if let since = lock.lockedSince {
                    SystemLabel(.lockedSince(time: Formats.time(since)))
                } else {
                    SystemLabel(.lockLocked)
                }
                Text(lock.usesBiometry ? .lockedTitleTouchID : .lockedTitle)
                    .font(Theme.sans(30, weight: .semibold))
                    .kerning(-0.45)
                    .foregroundStyle(Color.ink)
                // The delay is read from the settings the lock obeys: the sentence cannot drift from what it does.
                Text(detail)
                    .font(Theme.sans(14))
                    .foregroundStyle(Color.secondaryInk)
                    .lineSpacing(4)
                    .frame(width: 440, alignment: .leading)
                    .padding(.bottom, 16)
                let icon: ImageResource = lock.usesBiometry ? .Icons.touchid : .Icons.unlock
                ActionButton(title: .lockedUnlock, size: .large, key: "↵", icon: icon) {
                    model.unlock()
                }
            }
            .frame(width: 460, alignment: .leading)
            .padding(.leading, 120)
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)

            Rule()
            HStack(spacing: 16) {
                // How the sync is doing, how many entries: nothing here says
                // what is inside.
                HStack(spacing: 8) {
                    let vault = model.vault
                    let summary = SyncSummary(badge: vault.syncBadge, lastSync: vault.syncStatus?.lastSync)
                    SyncDot(badge: vault.syncBadge)
                    SystemLabel(summary.title, color: .ink)
                    if let detail = summary.detail {
                        SystemLabel(verbatim: "·", color: .ink)
                        SystemLabel(detail, color: .ink)
                    }
                    if vault.isLoaded, vault.failure == nil {
                        SystemLabel(verbatim: "·")
                        SystemLabel(.listCount(count: vault.entries.count))
                    }
                }
                Spacer(minLength: 16)
                KeyHintButton(key: "↵", label: .footerUnlock) { model.unlock() }
                KeyHint(key: "⌘Q", action: .footerQuit)
            }
            .padding(.leading, 24)
            .padding(.trailing, 16)
            .frame(height: 35)
            .background(Color.surface)
        }
    }
}
