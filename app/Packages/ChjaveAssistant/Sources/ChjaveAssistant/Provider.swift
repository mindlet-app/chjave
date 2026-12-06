import Foundation

/// A service that runs a language model: Anthropic today, others later.
///
/// A provider knows its address, its models and how to authenticate. It
/// knows nothing of passwords: it sends instructions and a prompt, and
/// returns a JSON object that follows the schema it was given. What goes
/// into the prompt is decided before, by `Filer`.
public protocol AssistantProvider: Sendable {
    /// Stable, for the settings and the Keychain: "anthropic".
    var id: String { get }
    /// As people know it: "Anthropic".
    var name: String { get }
    /// The models offered, the recommended one first.
    var models: [ModelChoice] { get }
    /// Asks the model. The answer is a JSON object that follows `request.schema`.
    func complete(_ request: CompletionRequest, apiKey: String) async throws -> JSONValue
}

extension AssistantProvider {
    public var defaultModel: ModelChoice { models[0] }

    /// `id` if the provider offers it, else its recommended model.
    public func model(_ id: String) -> ModelChoice {
        models.first { $0.id == id } ?? defaultModel
    }
}

/// A model a provider offers.
public struct ModelChoice: Sendable, Hashable, Identifiable {
    /// What the provider's API calls it: "claude-haiku-5-5".
    public let id: String
    /// What the settings show: "Haiku 5.5".
    public let name: String

    public init(id: String, name: String) {
        self.id = id
        self.name = name
    }
}

/// One question to a model, in a form every provider can send.
public struct CompletionRequest: Sendable, Equatable {
    public var model: String
    /// What the model is and how it answers: the system prompt.
    public var instructions: String
    /// The question itself.
    public var prompt: String
    /// The JSON Schema the answer must follow.
    public var schema: JSONValue
    /// Room for the answer, thinking included.
    public var maxTokens: Int
    /// How much the model thinks before answering. Thinking is paid for.
    public var effort: Effort

    public init(
        model: String, instructions: String, prompt: String, schema: JSONValue, maxTokens: Int = 4096,
        effort: Effort = .low
    ) {
        self.model = model
        self.instructions = instructions
        self.prompt = prompt
        self.schema = schema
        self.maxTokens = maxTokens
        self.effort = effort
    }
}

/// How much a model thinks: filing one entry needs little, a plan for a
/// whole store more.
public enum Effort: String, Sendable {
    case low, medium, high
}

/// Why the assistant gave no answer, whichever the provider.
public enum AssistantError: Error, Equatable, Sendable {
    /// No key was saved for this provider.
    case noKey
    /// The provider does not accept the key: mistyped, revoked.
    case keyRejected
    /// The account behind the key has no credit left.
    case noCredit
    /// Too many questions at once: try again in a moment.
    case busy
    /// The provider is down or overloaded.
    case unavailable
    /// No network.
    case offline
    /// The model declined to answer.
    case refused
    /// The answer is not what was asked for.
    case unreadable(String)
    /// Any other refusal of the provider, with its own words.
    case rejected(status: Int, message: String)
}

/// Sends a request over HTTP. Tests replace it; the app uses `URLSessionTransport`.
public protocol HTTPTransport: Sendable {
    func send(_ request: URLRequest) async throws -> (Data, HTTPURLResponse)
}

/// The real network, without cookies or cache: nothing of a question stays on disk.
public struct URLSessionTransport: HTTPTransport {
    private static let session = URLSession(configuration: .ephemeral)

    public init() {}

    public func send(_ request: URLRequest) async throws -> (Data, HTTPURLResponse) {
        let data: Data
        let response: URLResponse
        do {
            (data, response) = try await Self.session.data(for: request)
        } catch let error as URLError where error.code != .cancelled {
            throw AssistantError.offline
        }
        guard let http = response as? HTTPURLResponse else { throw AssistantError.unreadable("not HTTP") }
        return (data, http)
    }
}

/// Every provider Chjave knows, in the order the settings show them.
public enum Providers {
    public static func all(transport: any HTTPTransport = URLSessionTransport()) -> [any AssistantProvider] {
        [AnthropicProvider(transport: transport)]
    }
}
