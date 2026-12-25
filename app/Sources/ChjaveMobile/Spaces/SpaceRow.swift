import ChjaveCore
import ChjaveKit
import SwiftUI

/// A space in a list: its name, what it holds, and where its repository
/// stands. "" is the store itself, « Personal ».
struct SpaceRow: View {
    @Environment(PhoneVault.self) private var vault
    let space: String

    var body: some View {
        NavigationLink(value: Route.folder(space)) {
            HStack(spacing: 12) {
                Icon(space.isEmpty ? .Icons.lock : .Icons.user)
                    .foregroundStyle(.ink)
                VStack(alignment: .leading, spacing: 3) {
                    Self.name(of: space)
                        .font(.inter(17, weight: .semibold))
                        .foregroundStyle(.ink)
                        .lineLimit(1)
                    HStack(spacing: 12) {
                        SystemLabel("\(vault.entries(in: space).count) entries")
                        SyncState(space: space, showsAge: true)
                    }
                    if let keys = vault.spaceKeys[space], keys.asks > 0 {
                        SystemLabel(keys.yoursWaiting == nil ? "Key to check" : "Waiting", color: .warning)
                    }
                }
            }
            .padding(.vertical, 6)
        }
        .listRowBackground(Color.paper)
    }

    static func name(of space: String) -> Text {
        space.isEmpty ? Text("Personal") : Text(verbatim: space)
    }
}

/// A space the person has on another device: joined here in one step more.
struct AbsentSpaceRow: View {
    let space: String
    let join: () -> Void

    var body: some View {
        Button(action: join) {
            HStack(spacing: 12) {
                Icon(.Icons.user)
                    .foregroundStyle(.tertiaryInk)
                VStack(alignment: .leading, spacing: 3) {
                    Text(verbatim: space)
                        .font(.inter(17, weight: .semibold))
                        .foregroundStyle(.secondaryInk)
                        .lineLimit(1)
                    SystemLabel("On another of your devices")
                }
                Spacer(minLength: 8)
                Text("Join")
                    .font(.inter(16, weight: .semibold))
                    .foregroundStyle(.ink)
            }
            .padding(.vertical, 6)
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .listRowBackground(Color.paper)
    }
}

/// What the join screen opens on: a name when the space is already known.
struct JoinRequest: Identifiable {
    var name = ""
    var id: String { name }
}
