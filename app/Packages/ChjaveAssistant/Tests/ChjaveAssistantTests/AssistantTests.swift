import Foundation
import Testing

@testable import ChjaveAssistant

/// A network that answers from a script and keeps what was sent.
final class FakeTransport: HTTPTransport, @unchecked Sendable {
    private let lock = NSLock()
    private var sent: [URLRequest] = []
    let status: Int
    let body: Data

    init(status: Int = 200, body: String) {
        self.status = status
        self.body = Data(body.utf8)
    }

    var requests: [URLRequest] { lock.withLock { sent } }

    func send(_ request: URLRequest) async throws -> (Data, HTTPURLResponse) {
        lock.withLock { sent.append(request) }
        let response = HTTPURLResponse(url: request.url!, statusCode: status, httpVersion: nil, headerFields: nil)!
        return (body, response)
    }
}

/// A Messages API response whose text block is `answer`, after a thinking block.
func message(_ answer: String, stop: String = "end_turn") throws -> String {
    let body: JSONValue = [
        "type": "message", "role": "assistant", "stop_reason": .string(stop),
        "content": [
            ["type": "thinking", "thinking": "", "signature": "abc"],
            ["type": "text", "text": .string(answer)],
        ],
    ]
    return String(decoding: try body.encoded(), as: UTF8.self)
}

let store = ["perso/github.com", "perso/qonto.com", "mindlet/github.com", "mindlet/google.com/contact"]

func request(_ sharing: Sharing) -> FilingRequest {
    FilingRequest(
        description: "le compte Qonto de Mindlet, avec mehdi@example.com", entries: store, sharing: sharing,
        language: "fr")
}

@Suite struct WhatIsSent {
    @Test func theSentenceAlone() {
        let prompt = Filer.prompt(for: request(.sentence))
        #expect(prompt.contains("le compte Qonto de Mindlet"))
        #expect(!prompt.contains("perso/"))
        #expect(!prompt.contains("<folders>"))
        #expect(!prompt.contains("github"))
        #expect(prompt.contains("Write the reason in French."))
    }

    @Test func theFoldersButNoEntry() {
        let prompt = Filer.prompt(for: request(.folders))
        #expect(prompt.contains("<folders>\nmindlet\nmindlet/google.com\nperso\n</folders>"))
        #expect(!prompt.contains("github"))
        #expect(!prompt.contains("contact"))
    }

    @Test func everyName() {
        let prompt = Filer.prompt(for: request(.names))
        for entry in store { #expect(prompt.contains(entry)) }
    }

    @Test func foldersAtEveryDepth() {
        #expect(Filer.folders(of: ["a/b/c", "a/d", "e"]) == ["a", "a/b"])
    }
}

@Suite struct TheAnthropicRequest {
    @Test func headersAndBody() async throws {
        let transport = FakeTransport(
            body: try message(#"{"path":"x","username":"","url":"","notes":"","env":"","reason":"","similar":[]}"#))
        let provider = AnthropicProvider(transport: transport)
        _ = try await Filer.suggest(request(.folders), provider: provider, model: "claude-haiku-5-5", apiKey: "test-key")

        let sent = try #require(transport.requests.first)
        #expect(sent.url == AnthropicProvider.endpoint)
        #expect(sent.httpMethod == "POST")
        #expect(sent.value(forHTTPHeaderField: "x-api-key") == "test-key")
        #expect(sent.value(forHTTPHeaderField: "anthropic-version") == "2026-10-21")
        let body = try JSONValue.decode(try #require(sent.httpBody))
        #expect(body["model"] == "claude-haiku-5-5")
        #expect(body["output_config"]?["effort"] == "low")
        #expect(body["output_config"]?["format"]?["type"] == "json_schema")
        #expect(body["output_config"]?["format"]?["schema"] == Filer.schema)
        #expect(body["system"]?.string?.contains("pass") == true)
        #expect(body["messages"]?.array?.first?["content"]?.string?.contains("Qonto") == true)
    }

    @Test func theKeyIsNeverInTheBody() throws {
        let provider = AnthropicProvider(transport: FakeTransport(body: ""))
        let completion = CompletionRequest(model: "m", instructions: "i", prompt: "p", schema: [:])
        let sent = try provider.urlRequest(for: completion, apiKey: "test-key")
        #expect(!String(decoding: sent.httpBody ?? Data(), as: UTF8.self).contains("test-key"))
    }
}

@Suite struct TheAnswer {
    func suggest(_ answer: String, _ sharing: Sharing = .names) async throws -> FilingSuggestion {
        let provider = AnthropicProvider(transport: FakeTransport(body: try message(answer)))
        return try await Filer.suggest(request(sharing), provider: provider, model: "m", apiKey: "k")
    }

    @Test func readsTheTextBlockAfterThinking() async throws {
        let suggestion = try await suggest(
            #"{"path":" /mindlet/qonto.com/ ","username":"mehdi@example.com","url":"https://app.qonto.com","notes":"","env":"","reason":"Compte de la société.","similar":[]}"#
        )
        #expect(suggestion.path == "mindlet/qonto.com")
        #expect(suggestion.username == "mehdi@example.com")
        #expect(suggestion.url == "https://app.qonto.com")
        #expect(suggestion.reason == "Compte de la société.")
        #expect(!suggestion.exists)
    }

    @Test func similarOnlyNamesRealEntries() async throws {
        let suggestion = try await suggest(
            #"{"path":"mindlet/qonto.com","username":"","url":"","notes":"","env":"","reason":"","similar":["perso/qonto.com","perso/invented.com"]}"#
        )
        #expect(suggestion.similar == ["perso/qonto.com"])
    }

    @Test func findsTheSameDomainEvenWithTheSentenceAlone() async throws {
        let suggestion = try await suggest(
            #"{"path":"mindlet/qonto.com","username":"","url":"","notes":"","env":"","reason":"","similar":[]}"#, .sentence)
        #expect(suggestion.similar == ["perso/qonto.com"])
    }

    @Test func saysWhenThePathIsTaken() async throws {
        let suggestion = try await suggest(
            #"{"path":"perso/github.com","username":"","url":"","notes":"","env":"","reason":"","similar":["perso/github.com"]}"#
        )
        #expect(suggestion.exists)
        #expect(suggestion.similar == ["mindlet/github.com"])
    }

    @Test func findsTheSameSiteWrittenWithoutItsDomain() {
        let entries = ["banque/qonto", "perso/www.qonto.com", "perso/qontoz", "app/x", "mindlet/qonto.com/admin"]
        #expect(
            Filer.lookalikes(of: "mindlet/qonto.com", in: entries)
                == ["banque/qonto", "mindlet/qonto.com/admin", "perso/www.qonto.com"])
        // A name with no dot says no site: nothing is guessed.
        #expect(Filer.lookalikes(of: "perso/wifi-home", in: ["perso/wifi-home"]).isEmpty)
    }

    @Test func aSecretForDevelopersGetsItsVariable() async throws {
        let suggestion = try await suggest(
            #"{"path":"mindlet/dev/stripe-test","username":"","url":"","notes":"","env":"stripe_secret_key","reason":"","similar":[]}"#
        )
        #expect(suggestion.path == "mindlet/dev/stripe-test")
        #expect(suggestion.env == "STRIPE_SECRET_KEY")
        let wrong = try await suggest(
            #"{"path":"mindlet/dev/x","username":"","url":"","notes":"","env":"STRIPE-KEY","reason":"","similar":[]}"#
        )
        #expect(wrong.env == "")
    }

    @Test func theInstructionsKnowDevSecrets() {
        #expect(Filer.instructions.contains("mindlet/dev/stripe-test"))
        #expect(Filer.schema["required"]?.array?.contains("env") == true)
    }

    @Test func dropsDotsAndEmptyParts() {
        #expect(Filer.clean("../perso//./github.com/") == "perso/github.com")
    }

    @Test func noPathIsNoAnswer() async {
        await #expect(throws: AssistantError.unreadable("no path")) {
            try await suggest(#"{"path":" ","username":"","url":"","notes":"","env":"","reason":"","similar":[]}"#)
        }
    }
}

@Suite struct WhenItFails {
    func failure(status: Int = 200, body: String) async -> AssistantError? {
        let provider = AnthropicProvider(transport: FakeTransport(status: status, body: body))
        do {
            _ = try await Filer.suggest(request(.folders), provider: provider, model: "m", apiKey: "k")
            return nil
        } catch {
            return error as? AssistantError
        }
    }

    func error(_ type: String, _ message: String = "") -> String {
        #"{"type":"error","error":{"type":"\#(type)","message":"\#(message)"}}"#
    }

    @Test func aRefusal() async throws {
        #expect(await failure(body: try message("", stop: "refusal")) == .refused)
    }

    @Test func aBadKey() async {
        #expect(await failure(status: 401, body: error("authentication_error")) == .keyRejected)
    }

    @Test func noCredit() async {
        #expect(await failure(status: 402, body: error("billing_error")) == .noCredit)
        #expect(
            await failure(status: 400, body: error("invalid_request_error", "Your credit balance is too low"))
                == .noCredit)
    }

    @Test func busyAndDown() async {
        #expect(await failure(status: 429, body: error("rate_limit_error")) == .busy)
        #expect(await failure(status: 529, body: error("overloaded_error")) == .unavailable)
        #expect(await failure(status: 500, body: "<html>") == .unavailable)
    }

    @Test func anyOtherRefusalKeepsItsWords() async {
        #expect(
            await failure(status: 400, body: error("invalid_request_error", "model: not found"))
                == .rejected(status: 400, message: "model: not found"))
    }

    @Test func textThatIsNotJSON() async throws {
        #expect(await failure(body: try message("Sure! Here it is")) == .unreadable("no JSON object in the answer"))
    }
}

@Suite struct Tidying {
    let request = TidyRequest(
        entries: ["perso/netflix", "perso/amazon", "travail/notion", "banque/qonto"], sharedFolders: ["travail"],
        language: "fr")

    func plan(_ answer: String) async throws -> TidyPlan {
        let provider = AnthropicProvider(transport: FakeTransport(body: try message(answer)))
        return try await Tidier.plan(request, provider: provider, model: "m", apiKey: "k")
    }

    @Test func onlyNamesAndSharedFoldersAreSent() {
        let prompt = Tidier.prompt(for: request)
        #expect(prompt.contains("<entries>\nbanque/qonto\nperso/amazon\nperso/netflix\ntravail/notion\n</entries>"))
        #expect(prompt.contains("<shared>\ntravail\n</shared>"))
        #expect(prompt.contains("in French."))
    }

    @Test func asksForMoreThinking() async throws {
        let transport = FakeTransport(body: try message(#"{"summary":"","moves":[]}"#))
        _ = try await Tidier.plan(request, provider: AnthropicProvider(transport: transport), model: "m", apiKey: "k")
        let body = try JSONValue.decode(try #require(transport.requests.first?.httpBody))
        #expect(body["output_config"]?["effort"] == "medium")
        #expect(body["output_config"]?["format"]?["schema"] == Tidier.schema)
    }

    @Test func keepsOnlyMovesThatCanBeMade() async throws {
        let plan = try await plan(
            #"""
            {"summary":"Les sites portent leur domaine.","moves":[
              {"from":"perso/netflix","to":" /perso/netflix.com/ ","reason":"Le domaine du site."},
              {"from":"perso/invented","to":"perso/invented.com","reason":""},
              {"from":"perso/netflix","to":"perso/netflix.fr","reason":"Deux fois la même."},
              {"from":"perso/amazon","to":"perso/netflix.com","reason":"Destination prise."},
              {"from":"banque/qonto","to":"travail/notion","reason":"Une entrée existe."},
              {"from":"banque/qonto","to":"travail/notion/qonto","reason":"Sous une entrée."},
              {"from":"perso/amazon","to":"perso/amazon","reason":"Ne bouge pas."},
              {"from":"banque/qonto","to":"banque/qonto.com","reason":"Le domaine."}
            ]}
            """#)
        #expect(plan.summary == "Les sites portent leur domaine.")
        #expect(
            plan.moves == [
                Move(from: "perso/netflix", to: "perso/netflix.com", reason: "Le domaine du site."),
                Move(from: "banque/qonto", to: "banque/qonto.com", reason: "Le domaine."),
            ])
    }

    @Test func noMovesIsNoAnswer() async {
        await #expect(throws: AssistantError.unreadable("no moves")) { try await plan(#"{"summary":"x"}"#) }
    }

    @Test func aPlanHasALimit() async throws {
        let entries = (1...40).map { "perso/site\($0)" }
        let moves = entries.map { #"{"from":"\#($0)","to":"\#($0).com","reason":""}"# }.joined(separator: ",")
        let provider = AnthropicProvider(transport: FakeTransport(body: try message(#"{"summary":"","moves":[\#(moves)]}"#)))
        let plan = try await Tidier.plan(
            TidyRequest(entries: entries, sharedFolders: [], language: "en"), provider: provider, model: "m", apiKey: "k")
        #expect(plan.moves.count == Tidier.maxMoves)
    }
}
