import ChjaveAssistant
import Foundation
import Observation

/// The assistant that files a new entry from a sentence: which provider,
/// which model, whether a key is saved, and the question itself.
///
/// The choices live in `SettingsModel`, the key in the keychain. What is
/// sent follows `SettingsModel.assistantSharing`; passwords never are.
@MainActor
@Observable
final class AssistantModel {
    /// Every provider Chjave knows, in the order the settings show them.
    let providers: [any AssistantProvider]
    private let settings: SettingsModel

    /// Whether a key is saved for the provider chosen.
    private(set) var hasKey = false

    init(settings: SettingsModel) {
        self.settings = settings
        var transport: any HTTPTransport = URLSessionTransport()
        #if DEBUG
            // Automated checks get a scripted answer, and send nothing.
            if ProcessInfo.processInfo.environment["CHJAVE_ASSISTANT_STUB"] == "1" { transport = StubTransport() }
        #endif
        providers = Providers.all(transport: transport)
        refresh()
    }

    /// The provider chosen, or the first one if the choice is unknown.
    var provider: any AssistantProvider {
        providers.first { $0.id == settings.assistantProvider } ?? providers[0]
    }

    /// The model chosen, or the provider's recommended one.
    var model: ModelChoice { provider.model(settings.assistantModel) }

    var sharing: Sharing {
        get { settings.assistantSharing }
        set { settings.assistantSharing = newValue }
    }

    /// True when a new entry can be described: a key is there.
    var isReady: Bool { hasKey }

    func choose(provider id: String) {
        settings.assistantProvider = id
        refresh()
    }

    func choose(model id: String) {
        settings.assistantModel = id
    }

    /// Looks again in the keychain.
    func refresh() {
        hasKey = Keychain.contains(provider.id)
    }

    func saveKey(_ key: String) throws {
        let key = key.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !key.isEmpty else { return }
        try Keychain.save(key, for: provider.id)
        refresh()
    }

    func forgetKey() throws {
        try Keychain.delete(provider.id)
        refresh()
    }

    /// Asks where the account described goes. `entries` are read here and
    /// sent only as far as the person chose.
    func suggest(_ description: String, entries: [String]) async throws -> FilingSuggestion {
        // macOS may ask whether Chjave can read its own item (a new build
        // of the app): the question must not freeze the window.
        let account = provider.id
        guard let key = await Task.detached(operation: { Keychain.read(account) }).value else {
            hasKey = false
            throw AssistantError.noKey
        }
        let request = FilingRequest(
            description: description, entries: entries, sharing: sharing,
            language: Bundle.main.preferredLocalizations.first ?? "en")
        return try await Filer.suggest(request, provider: provider, model: model.id, apiKey: key)
    }
}

#if DEBUG
    /// Answers like the Messages API, without the network: what the script
    /// of the automated checks expects.
    struct StubTransport: HTTPTransport {
        func send(_ request: URLRequest) async throws -> (Data, HTTPURLResponse) {
            try await Task.sleep(for: .milliseconds(400))
            // A sentence about Stripe asks for a secret for developers.
            let sentence = String(decoding: request.httpBody ?? Data(), as: UTF8.self).lowercased()
            let answer: JSONValue =
                sentence.contains("stripe")
                ? [
                    "path": "mindlet/dev/stripe-test", "username": "", "url": "", "notes": "Mode test de la boutique.",
                    "env": "STRIPE_SECRET_KEY", "reason": "Une clé d'API de la société va dans mindlet/dev.",
                    "similar": [],
                ]
                : [
                    "path": "mindlet/qonto.com", "username": "test@example.com", "url": "https://app.qonto.com",
                    "notes": "Compte bancaire de la société.", "env": "",
                    "reason": "Un compte de la société va dans mindlet.", "similar": [],
                ]
            let message: JSONValue = [
                "type": "message", "stop_reason": "end_turn",
                "content": [["type": "text", "text": .string(String(decoding: try answer.encoded(), as: UTF8.self))]],
            ]
            let response = HTTPURLResponse(url: request.url!, statusCode: 200, httpVersion: nil, headerFields: nil)!
            return (try message.encoded(), response)
        }
    }
#endif
