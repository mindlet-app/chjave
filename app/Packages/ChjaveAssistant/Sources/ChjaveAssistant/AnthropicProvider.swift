import Foundation

/// Claude, through the Messages API of Anthropic, over plain HTTP: there is
/// no official Anthropic SDK for Swift.
///
/// The answer is held to the schema by the API itself (structured outputs,
/// `output_config.format`), so it always parses. Effort is what the task
/// asks for: low to file an entry, more for a plan.
public struct AnthropicProvider: AssistantProvider {
    public static let endpoint = URL(string: "https://api.anthropic.com/v1/messages")!
    public static let apiVersion = "2026-10-21"

    public let id = "anthropic"
    public let name = "Anthropic"
    public let models = [
        ModelChoice(id: "claude-haiku-5-5", name: "Haiku 5.5"),
        ModelChoice(id: "claude-sonnet-5-5", name: "Sonnet 5.5"),
        ModelChoice(id: "claude-opus-5-5", name: "Opus 5.5"),
    ]

    private let transport: any HTTPTransport

    public init(transport: any HTTPTransport = URLSessionTransport()) {
        self.transport = transport
    }

    public func complete(_ request: CompletionRequest, apiKey: String) async throws -> JSONValue {
        let (data, response) = try await transport.send(try urlRequest(for: request, apiKey: apiKey))
        guard response.statusCode == 200 else { throw Self.failure(status: response.statusCode, body: data) }
        return try Self.answer(from: data)
    }

    /// The HTTP request for one question.
    public func urlRequest(for request: CompletionRequest, apiKey: String) throws -> URLRequest {
        let body: JSONValue = [
            "model": .string(request.model),
            "max_tokens": .number(Double(request.maxTokens)),
            "system": .string(request.instructions),
            "messages": [["role": "user", "content": .string(request.prompt)]],
            "output_config": [
                "effort": .string(request.effort.rawValue),
                "format": ["type": "json_schema", "schema": request.schema],
            ],
        ]
        // Thinking longer takes longer.
        var urlRequest = URLRequest(url: Self.endpoint, timeoutInterval: request.effort == .low ? 60 : 180)
        urlRequest.httpMethod = "POST"
        urlRequest.setValue("application/json", forHTTPHeaderField: "content-type")
        urlRequest.setValue(apiKey, forHTTPHeaderField: "x-api-key")
        urlRequest.setValue(Self.apiVersion, forHTTPHeaderField: "anthropic-version")
        urlRequest.httpBody = try body.encoded()
        return urlRequest
    }

    /// The JSON object written by the model. A response can start with
    /// thinking blocks: only the text blocks are read, by their type.
    static func answer(from data: Data) throws -> JSONValue {
        guard let message = try? JSONValue.decode(data) else { throw AssistantError.unreadable("not JSON") }
        switch message["stop_reason"]?.string {
        case "refusal": throw AssistantError.refused
        case "max_tokens": throw AssistantError.unreadable("cut short")
        default: break
        }
        let text = (message["content"]?.array ?? [])
            .filter { $0["type"]?.string == "text" }
            .compactMap { $0["text"]?.string }
            .joined()
        guard let answer = try? JSONValue.decode(Data(text.utf8)), case .object = answer else {
            throw AssistantError.unreadable("no JSON object in the answer")
        }
        return answer
    }

    /// What an error response means. Anthropic says it twice: the status,
    /// and a type in the body.
    static func failure(status: Int, body: Data) -> AssistantError {
        let error = (try? JSONValue.decode(body))?["error"]
        let type = error?["type"]?.string ?? ""
        let message = error?["message"]?.string ?? ""
        switch (status, type) {
        case (401, _), (403, _), (_, "authentication_error"), (_, "permission_error"): return .keyRejected
        case (402, _), (_, "billing_error"): return .noCredit
        // An empty balance has also been told as a plain bad request.
        case (400, _) where message.localizedCaseInsensitiveContains("credit balance"): return .noCredit
        case (429, _), (_, "rate_limit_error"): return .busy
        case (500..., _), (_, "overloaded_error"), (_, "api_error"): return .unavailable
        default: return .rejected(status: status, message: message)
        }
    }
}
