import ChjaveCore
import SwiftUI

/// The versions of an entry, newest first. Every save is a commit: nothing
/// is ever overwritten, and any version can come back.
struct HistoryView: View {
    @Environment(VaultModel.self) private var vault
    let path: String

    @State private var versions: [Version] = []
    @State private var author: String?
    @State private var failure: String?
    @State private var isLoading = true

    var body: some View {
        List {
            Section {
                ForEach(Array(versions.enumerated()), id: \.element.commit.id) { index, version in
                    NavigationLink(value: VersionRoute(path: path, version: version, number: versions.count - index, isCurrent: index == 0)) {
                        row(version, number: versions.count - index, isCurrent: index == 0)
                    }
                    .listRowBackground(Color.paper)
                }
                if !versions.isEmpty {
                    Text("Each save is a version, kept in the Git history. Open one to read it or bring its fields back.")
                        .font(.inter(14, relativeTo: .footnote))
                        .foregroundStyle(.secondaryInk)
                        .padding(.top, 12)
                        .listRowBackground(Color.paper)
                        .listRowSeparator(.hidden)
                }
            } header: {
                HStack {
                    SystemLabel("Versions")
                    Spacer()
                    SystemLabel("\(versions.count) versions")
                }
            }
        }
        .listStyle(.plain)
        .scrollContentBackground(.hidden)
        .background(Color.paper)
        .overlay {
            if isLoading {
                ProgressView()
            } else if let failure {
                ContentUnavailableView {
                    Label("No history", image: "Icons/history")
                } description: {
                    Text(failure)
                }
            }
        }
        .navigationTitle("History")
        .navigationBarTitleDisplayMode(.inline)
        .navigationDestination(for: VersionRoute.self) { route in
            VersionView(route: route)
        }
        .task { await load() }
        .refreshable { await load() }
    }

    private func row(_ version: Version, number: Int, isCurrent: Bool) -> some View {
        HStack(alignment: .top, spacing: 12) {
            Text(verbatim: "v\(number)")
                .font(.mono(13))
                .foregroundStyle(isCurrent ? Color.ink : .secondaryInk)
                .frame(width: 34, alignment: .leading)
            VStack(alignment: .leading, spacing: 3) {
                Text(verbatim: sentence(for: version.commit))
                    .font(.inter(16, weight: isCurrent ? .semibold : .regular))
                    .foregroundStyle(.ink)
                HStack(spacing: 6) {
                    SystemLabel(verbatim: Date(timeIntervalSince1970: Double(version.commit.date)).formatted(date: .abbreviated, time: .shortened))
                    SystemLabel(verbatim: "·")
                    if version.commit.author == author {
                        SystemLabel("You")
                    } else {
                        SystemLabel(verbatim: version.commit.author)
                    }
                }
                if isCurrent {
                    Tag(text: "Current")
                        .padding(.top, 2)
                }
            }
        }
        .padding(.vertical, 6)
    }

    private func load() async {
        do {
            versions = try await vault.versions(of: path)
            author = await vault.author()
            failure = nil
        } catch {
            failure = describe(error)
        }
        isLoading = false
    }
}

/// One version of an entry, in the history.
struct VersionRoute: Hashable {
    let path: String
    let version: Version
    /// "v3": the oldest is v1.
    let number: Int
    let isCurrent: Bool
}
