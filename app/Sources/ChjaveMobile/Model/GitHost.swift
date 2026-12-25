import Foundation

/// Where the store is hosted. On a host Chjave knows, only the owner and the
/// repository are left to type; anywhere else, the full address.
enum GitHost: String, CaseIterable, Identifiable {
    case github, gitlab, codeberg, other

    var id: Self { self }

    var domain: String? {
        switch self {
        case .github: "github.com"
        case .gitlab: "gitlab.com"
        case .codeberg: "codeberg.org"
        case .other: nil
        }
    }

    /// Its own name, the same in every language. None for another server.
    var name: String? {
        switch self {
        case .github: "GitHub"
        case .gitlab: "GitLab"
        case .codeberg: "Codeberg"
        case .other: nil
        }
    }

    /// What comes before the owner and the repository, over SSH.
    var prefix: String? { domain.map { "git@\($0):" } }

    /// Where its site keeps the deploy keys of a repository.
    var deployKeysPlace: String? {
        switch self {
        case .github, .codeberg: "Settings › Deploy keys"
        case .gitlab: "Settings › Repository › Deploy keys"
        case .other: nil
        }
    }

    /// The Git address of what was typed, empty if nothing was.
    func address(of typed: String) -> String {
        guard let prefix else { return typed.trimmingCharacters(in: .whitespacesAndNewlines) }
        let path = Self.bare(typed)
        return path.isEmpty ? "" : "\(prefix)\(path).git"
    }

    /// An address cut into its host and what is left to type. HTTPS stays a
    /// full address: it signs in with a token, not with the SSH key.
    static func split(_ address: String) -> (host: GitHost, typed: String) {
        let address = address.trimmingCharacters(in: .whitespacesAndNewlines)
        if address.isEmpty { return (.github, "") }
        for host in allCases {
            guard let domain = host.domain else { continue }
            for start in ["git@\(domain):", "ssh://git@\(domain)/"] {
                if let range = address.range(of: start, options: [.anchored, .caseInsensitive]) {
                    return (host, bare(String(address[range.upperBound...])))
                }
            }
        }
        return (.other, address)
    }

    /// The owner and the repository of an address of any form.
    static func path(of address: String) -> String {
        var rest = address[...]
        if let scheme = rest.range(of: "://") {
            rest = rest[scheme.upperBound...]
            rest = rest.firstIndex(of: "/").map { rest[$0...] } ?? ""
        } else if let colon = rest.firstIndex(of: ":") {
            rest = rest[rest.index(after: colon)...]
        }
        return bare(String(rest))
    }

    /// Without the slashes around it, nor the `.git` at its end.
    private static func bare(_ path: String) -> String {
        var path = path.trimmingCharacters(in: .whitespacesAndNewlines.union(["/"]))
        if path.lowercased().hasSuffix(".git") { path.removeLast(4) }
        return path
    }
}
