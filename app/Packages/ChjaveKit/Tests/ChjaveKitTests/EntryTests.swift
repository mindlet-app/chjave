import ChjaveCore
import Foundation
import Testing

@testable import ChjaveKit

struct EntryTests {
    @Test func fieldsReadAndCopyWhatTheyName() {
        let full = SecretData(
            password: "p", username: "ada", url: "site.example", otpUri: "otpauth://x", env: "TOKEN",
            expires: "2027-01-01", notes: "n")
        for field in EntryField.allCases {
            var target = SecretData.with()
            field.copy(from: full, to: &target)
            #expect(EntryField.differences(target, .with()) == [field])
            #expect(field.value(in: target) == field.value(in: full))
        }
    }

    @Test func aTrailingNewLineIsNotADifference() {
        #expect(EntryField.differences(.with(notes: "a\n"), .with(notes: "a")).isEmpty)
        #expect(EntryField.differences(.with(username: ""), .with()).isEmpty)
    }

    @Test func aDraftKeepsWhatTheEntryHad() {
        let secret = SecretData.with(password: " p ", username: "ada", url: "site.example", notes: "n")
        #expect(SecretDraft(secret).secret(for: "vela/site") == secret)
    }

    @Test func aDraftBuildsTheAddressOfATypedKey() {
        var draft = SecretDraft()
        #expect(!draft.otpIsInvalid(for: "vela/site"))
        draft.otp = "JBSW Y3DP EHPK 3PXP"
        #expect(draft.otpAddress(for: "vela/site")?.hasPrefix("otpauth://totp/") == true)
        #expect(OtpCode.from(draft.otpAddress(for: "vela/site"))?.spaced.count == 7)
        draft.otp = "not a key!"
        #expect(draft.otpIsInvalid(for: "vela/site"))
        #expect(draft.secret(for: "vela/site").otpUri == nil)
    }

    @Test func aDraftSaysWhichFieldIsWrong() {
        var draft = SecretDraft()
        draft.env = "2FA"
        draft.expires = "tomorrow"
        #expect(draft.envIsInvalid)
        #expect(draft.expiresIsInvalid)
        draft.env = "API_KEY"
        draft.expires = "2027-02-28"
        #expect(!draft.envIsInvalid)
        #expect(!draft.expiresIsInvalid)
    }

    @Test func favoritesGoByNameAndTheOthersByUse() {
        let entries: [Entry] = [
            .named("b", lastUsed: 3), .named("z", isFavorite: true), .named("a", lastUsed: 9),
            .named("vela/c", isFavorite: true), .named("never"),
        ]
        #expect(entries.favorites.map(\.path) == ["vela/c", "z"])
        #expect(entries.lastUsed.map(\.path) == ["a", "b"])
        #expect(entries.favoritesFirst.map(\.path) == ["vela/c", "z", "b", "a", "never"])
    }

    @Test func expiriesCountTheDays() throws {
        let now = try #require(ISO8601DateFormatter().date(from: "2027-01-10T12:00:00Z"))
        #expect(Expiry("2027-01-10", now: now) == .expired(days: 0))
        #expect(Expiry("2027-01-05", now: now) == .expired(days: 5))
        #expect(Expiry("2027-02-01", now: now) == .soon(days: 22))
        #expect(Expiry("2027-12-31", now: now)?.isDue == false)
        #expect(Expiry("soon", now: now) == nil)
        #expect(Expiry(nil, now: now) == nil)

        let entries: [Entry] = [
            .named("later", expires: "2027-12-31"), .named("soon", expires: "2027-01-20"),
            .named("past", expires: "2027-01-01"), .named("never"),
        ]
        #expect(entries.due(at: now).map(\.entry.path) == ["past", "soon"])
    }
}

@MainActor
struct GeneratorSettingsTests {
    private let suite = "chjavekit-\(UUID().uuidString)"

    @Test func theRecipeSurvivesARelaunch() throws {
        let defaults = try #require(UserDefaults(suiteName: suite))
        defer { defaults.removePersistentDomain(forName: suite) }
        let settings = GeneratorSettings(defaults: defaults)
        #expect(settings.recipe == .random(length: 20, digits: true, symbols: true, avoidLookalikes: false))
        settings.length = 32
        settings.symbols = false
        settings.kind = .pin
        settings.length = 99

        let again = GeneratorSettings(defaults: defaults)
        #expect(again.recipe == .pin(length: 12))
        again.kind = .random
        #expect(again.recipe == .random(length: 32, digits: true, symbols: false, avoidLookalikes: false))
        #expect(again.make().password.count == 32)
    }
}
