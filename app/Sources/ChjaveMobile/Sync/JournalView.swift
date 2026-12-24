import ChjaveCore
import SwiftUI

/// The history of the store, read as a journal: what waits to be sent,
/// then one line per change, grouped by day. Never a value.
struct JournalView: View {
    @Environment(VaultModel.self) private var vault
    @State private var pending: [Commit] = []
    @State private var days: [(date: Date, commits: [Commit])] = []
    @State private var author: String?
    @State private var isLoading = true

    var body: some View {
        List {
            if !pending.isEmpty {
                Section {
                    ForEach(pending, id: \.id) { commit in
                        line(commit, isPending: true)
                    }
                } header: {
                    SystemLabel("Waiting to be sent")
                }
            }
            ForEach(days, id: \.date) { day in
                Section {
                    ForEach(day.commits, id: \.id) { commit in
                        line(commit, isPending: false)
                    }
                } header: {
                    SystemLabel(verbatim: day.date.formatted(.dateTime.weekday(.wide).day().month(.wide)))
                }
            }
        }
        .listStyle(.plain)
        .scrollContentBackground(.hidden)
        .background(Color.paper)
        .overlay {
            if isLoading {
                ProgressView()
            } else if pending.isEmpty, days.isEmpty {
                ContentUnavailableView("No changes yet", image: "Icons/history")
            }
        }
        .navigationTitle("Journal")
        .navigationBarTitleDisplayMode(.inline)
        .task { await load() }
        .refreshable {
            await vault.synchronize()
            await load()
        }
    }

    private func line(_ commit: Commit, isPending: Bool) -> some View {
        VStack(alignment: .leading, spacing: 3) {
            Text(verbatim: sentence(for: commit))
                .font(.inter(16))
                .foregroundStyle(.ink)
            HStack(spacing: 6) {
                if let subject = subject(of: commit) {
                    SystemLabel(verbatim: subject, color: .ink)
                    SystemLabel(verbatim: "·")
                }
                SystemLabel(verbatim: Date(timeIntervalSince1970: Double(commit.date)).formatted(date: .omitted, time: .shortened))
                SystemLabel(verbatim: "·")
                if commit.author == author {
                    SystemLabel("You")
                } else {
                    SystemLabel(verbatim: commit.author)
                }
                if isPending {
                    Spacer()
                    Tag(text: "To send")
                }
            }
        }
        .padding(.vertical, 4)
        .listRowBackground(Color.paper)
    }

    private func load() async {
        author = await vault.author()
        let (history, unsent) = await vault.journal()
        pending = history.filter { unsent.contains($0.id) }
        let calendar = Calendar.current
        let sent = Dictionary(grouping: history.filter { !unsent.contains($0.id) }) {
            calendar.startOfDay(for: Date(timeIntervalSince1970: Double($0.date)))
        }
        days = sent.keys.sorted(by: >).map { ($0, sent[$0] ?? []) }
        isLoading = false
    }
}
