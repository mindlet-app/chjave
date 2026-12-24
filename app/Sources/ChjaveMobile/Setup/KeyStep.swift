import SwiftUI
import UniformTypeIdentifiers

/// Step 2: the private key, exported from the Mac. Without it the entries
/// stay unreadable; it travels as it is on the Mac, protected by its
/// passphrase.
struct KeyStep: View {
    @Bindable var setup: SetupModel
    @State private var isImporting = false

    var body: some View {
        StepTitle(
            title: "Bring your private key.",
            text: "Without it, the entries stay unreadable. It travels as it is on your Mac: encrypted by its passphrase."
        )
        SystemLabel(verbatim: found, color: .ink)
        choice(
            title: "Import a file",
            text: "A key exported as .asc, received by AirDrop or in Files.",
            icon: .Icons.importFile
        ) {
            isImporting = true
        }
        // The system's paste button: iOS hands the text over without asking
        // "Allow paste?", since the person touched it.
        HStack(spacing: 12) {
            Text("Or paste the text of the export, copied on the Mac.")
                .font(.inter(15))
                .foregroundStyle(.secondaryInk)
            Spacer(minLength: 8)
            PasteButton(payloadType: String.self) { texts in
                guard let text = texts.first else { return }
                setup.importKey(text: text)
            }
            .buttonBorderShape(.roundedRectangle(radius: 0))
            .tint(.ink)
            .labelStyle(.titleAndIcon)
        }
        Notice(text: String(localized: "On the Mac: gpg --armor --export-secret-keys YOUR-KEY > key.asc, then AirDrop it. The passphrase is in neither the file nor the clipboard: without it, the key is useless. Chjave sends it nowhere: no server, no iCloud."))
        .fileImporter(isPresented: $isImporting, allowedContentTypes: [.data, .plainText, .text]) { result in
            guard case .success(let url) = result else { return }
            let granted = url.startAccessingSecurityScopedResource()
            defer { if granted { url.stopAccessingSecurityScopedResource() } }
            if let data = try? Data(contentsOf: url) {
                setup.importKey(data)
            }
        }
    }

    /// "11 entries · 3 folders": what the clone brought.
    private var found: String {
        String(localized: "\(setup.entryCount) entries") + " · " + String(localized: "\(setup.folderCount) folders")
    }

    private func choice(title: LocalizedStringKey, text: LocalizedStringKey, icon: ImageResource, action: @escaping () -> Void) -> some View {
        Button(action: action) {
            HStack(spacing: 14) {
                Icon(icon, size: 20)
                VStack(alignment: .leading, spacing: 3) {
                    Text(title)
                        .font(.inter(17, weight: .semibold))
                    Text(text)
                        .font(.inter(15))
                        .foregroundStyle(.secondaryInk)
                        .multilineTextAlignment(.leading)
                }
                Spacer(minLength: 8)
                Icon(.Icons.right, size: 16)
            }
            .foregroundStyle(.ink)
            .padding(16)
            .frame(maxWidth: .infinity, alignment: .leading)
            .border(Color.ink, width: 1)
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
    }
}
