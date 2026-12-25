import ChjaveKit
import SwiftUI

/// Ready: what was just done, with its figures, and the one thing left to do.
struct ReadyStep: View {
    let setup: SetupModel

    var body: some View {
        StepTitle(title: "Everything is here.")
        VStack(spacing: 0) {
            Rule(strong: true)
            line(done: true, title: "Repository fetched", detail: "\(setup.entryCount) entries, \(setup.folderCount) folders.")
            if let key = setup.key {
                line(done: true, title: "Key \(key.shortId)")
            }
            if setup.faceIDSaved { line(done: true, title: "Face ID") }
            line(done: false, title: "Keep an offline backup of your key.")
        }
        Button("Open the vault", action: setup.finish)
            .buttonStyle(.chjave)
    }

    private func line(done: Bool, title: LocalizedStringKey, detail: LocalizedStringKey? = nil) -> some View {
        VStack(spacing: 0) {
            HStack(alignment: .top, spacing: 12) {
                Icon(done ? .Icons.check : .Icons.warn, size: 16)
                    .foregroundStyle(done ? Color.onHighlight : .ink)
                    .frame(width: 22, height: 22)
                    .background(done ? Color.highlight : .clear)
                    .border(Color.ink, width: done ? 0 : 1)
                VStack(alignment: .leading, spacing: 3) {
                    Text(title)
                        .font(.inter(17))
                        .foregroundStyle(.ink)
                    if let detail {
                        Text(detail)
                            .font(.inter(15))
                            .foregroundStyle(.secondaryInk)
                    }
                }
                Spacer(minLength: 0)
            }
            .padding(.vertical, 12)
            Rule()
        }
    }
}
