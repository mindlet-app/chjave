import ChjaveKit
import SwiftUI

/// Ready: what was just done, with its figures. The last line says that the
/// key now lives in two places.
struct ReadyStep: View {
    let setup: SetupModel

    var body: some View {
        StepTitle(
            title: "Everything is here.",
            text: "The same vault as on your Mac, up to date, readable even without network."
        )
        VStack(spacing: 0) {
            Rule(strong: true)
            line(done: true, title: "Repository fetched", detail: "\(setup.entryCount) entries, \(setup.folderCount) folders.")
            if let key = setup.key {
                line(done: true, title: "Key \(Fingerprint.short(key.fingerprint))", detail: "Imported, protected by its passphrase.")
            }
            line(
                done: setup.faceIDSaved,
                title: "Face ID",
                detail: setup.faceIDSaved ? "Opens the vault." : "Off: the passphrase opens the vault."
            )
            line(done: false, title: "Your key lives in two places", detail: "Your Mac and this iPhone. Keep an offline backup all the same.")
        }
        Button("Open the vault", action: setup.finish)
            .buttonStyle(.chjave)
    }

    private func line(done: Bool, title: LocalizedStringKey, detail: LocalizedStringKey) -> some View {
        VStack(spacing: 0) {
            HStack(alignment: .top, spacing: 12) {
                Icon(done ? .Icons.check : .Icons.info, size: 16)
                    .foregroundStyle(done ? Color.onHighlight : .ink)
                    .frame(width: 22, height: 22)
                    .background(done ? Color.highlight : .clear)
                    .border(Color.ink, width: done ? 0 : 1)
                VStack(alignment: .leading, spacing: 3) {
                    Text(title)
                        .font(.inter(17))
                        .foregroundStyle(.ink)
                    Text(detail)
                        .font(.inter(15))
                        .foregroundStyle(.secondaryInk)
                }
                Spacer(minLength: 0)
            }
            .padding(.vertical, 12)
            Rule()
        }
    }
}
