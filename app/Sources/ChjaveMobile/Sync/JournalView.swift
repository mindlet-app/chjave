import ChjaveCore
import ChjaveKit
import SwiftUI

/// The history of the store, read as a journal: what waits to be sent,
/// then one line per change, grouped by day. Never a value.
struct JournalView: View {
    @Environment(PhoneVault.self) private var vault
    /// Nil until it was read.
    @State private var journal: Journal?

    var body: some View {
        List {
            if let pending = journal?.pending, !pending.isEmpty {
                Section {
                    ForEach(pending, id: \.rowId, content: row)
                } header: {
                    SystemLabel("Waiting to be sent")
                }
            }
            ForEach(journal?.days ?? []) { day in
                Section {
                    ForEach(day.lines, id: \.rowId, content: row)
                } header: {
                    SystemLabel(verbatim: day.date.formatted(.dateTime.weekday(.wide).day().month(.wide)))
                }
            }
        }
        .listStyle(.plain)
        .scrollContentBackground(.hidden)
        .background(Color.paper)
        .overlay {
            if journal == nil {
                ProgressView()
            } else if journal?.lines.isEmpty == true {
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

    private func row(_ line: Journal.Line) -> some View {
        VStack(alignment: .leading, spacing: 3) {
            Text(verbatim: line.change.sentence(in: line.commit))
                .font(.inter(16))
                .foregroundStyle(.ink)
            HStack(spacing: 6) {
                if let subject = line.change.subject {
                    SystemLabel(verbatim: subject, color: .ink)
                    SystemLabel(verbatim: "·")
                }
                SystemLabel(verbatim: line.date.formatted(date: .omitted, time: .shortened))
                SystemLabel(verbatim: "·")
                if line.isMine { SystemLabel("You") } else { SystemLabel(verbatim: line.commit.author) }
                if line.isPending {
                    Spacer()
                    Tag(text: "To send")
                }
            }
        }
        .padding(.vertical, 4)
        .listRowBackground(Color.paper)
    }

    private func load() async { journal = await vault.journal() }
}
