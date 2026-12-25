import Testing

@testable import ChjaveKit

struct IdentityTests {
    @Test(arguments: [
        ("Ada Lune <ada@example.org>", "Ada Lune", "ada@example.org"),
        ("<ada@example.org>", "ada@example.org", "ada@example.org"),
        ("Ada Lune", "Ada Lune", nil),
        ("Ada (work) <ada@example.org>", "Ada (work)", "ada@example.org"),
        ("Ada <>", "Ada", nil),
    ])
    func aUserIdGivesANameAndAnAddress(userId: String, name: String, email: String?) {
        #expect(Identity.name(of: userId) == name)
        #expect(Identity.email(of: userId) == email)
    }

    @Test func aFingerprintReadsInTwoLinesOfFiveGroups() {
        let fingerprint = "0123456789abcdef0123456789ABCDEF01234567"
        #expect(Fingerprint.lines(fingerprint) == ["0123 4567 89AB CDEF 0123", "4567 89AB CDEF 0123 4567"])
        #expect(Fingerprint.lines("0123 4567") == ["0123 4567"])
        #expect(Fingerprint.lines("") == [])
    }

    @Test func aShortFingerprintIsItsEnd() {
        #expect(Fingerprint.short("0123456789ABCDEF0123456789ABCDEF01234567") == "89AB CDEF 0123 4567")
        #expect(Fingerprint.short("ABCD") == "ABCD")
    }
}
