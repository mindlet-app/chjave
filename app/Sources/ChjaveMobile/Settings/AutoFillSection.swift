import AuthenticationServices
import SwiftUI

/// AutoFill: whether iOS offers the entries of Chjave above the keyboard,
/// and the way to its own settings, where that is decided.
struct AutoFillSection: View {
    @Environment(\.scenePhase) private var scenePhase
    @Environment(VaultModel.self) private var vault
    @State private var isOn: Bool?
    /// iOS did not turn it on: it does not always ask the person.
    @State private var needsSettings = false

    var body: some View {
        Section {
            if let isOn {
                LabeledContent("Status") {
                    Text(isOn ? "On" : "Off")
                }
                if isOn || needsSettings {
                    Button("Open the AutoFill settings") {
                        Task { try? await ASSettingsHelper.openCredentialProviderAppSettings() }
                    }
                } else {
                    Button("Turn AutoFill on") {
                        Task { await turnOn() }
                    }
                }
            }
        } header: {
            SystemLabel("AutoFill")
        } footer: {
            Text("In Safari and in apps, Chjave fills passwords and 2FA codes after Face ID. iOS is only told the names of your entries and their sites.")
        }
        // Back from the settings of iOS as well.
        .task(id: scenePhase) {
            guard scenePhase == .active else { return }
            isOn = await AutoFill.isOn()
        }
    }

    private func turnOn() async {
        let accepted = await ASSettingsHelper.requestToTurnOnCredentialProviderExtension()
        isOn = accepted
        needsSettings = !accepted
        // Tells iOS the entries at once.
        if accepted { await vault.synchronize() }
    }
}
