import Foundation
import Testing

@testable import ChjaveNotices

extension Topic {
    fileprivate static let changes = Topic("changes")
    fileprivate static let other = Topic("other")
}

/// Preferences that stay in memory: the tests leave no file behind.
final class MemoryDefaults: UserDefaults {
    private var values: [String: Any] = [:]

    override func set(_ value: Any?, forKey key: String) { values[key] = value }
    override func object(forKey key: String) -> Any? { values[key] }
    override func stringArray(forKey key: String) -> [String]? { values[key] as? [String] }
    override func dictionary(forKey key: String) -> [String: Any]? { values[key] as? [String: Any] }
}

@MainActor
struct NoticesTests {
    let center = RecordingNoticeCenter()
    let defaults = MemoryDefaults()
    let noon: Date
    let calendar: Calendar

    init() {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = TimeZone(identifier: "Europe/Paris")!
        self.calendar = calendar
        noon = calendar.date(from: DateComponents(year: 2026, month: 12, day: 24, hour: 12))!
    }

    func notices() -> Notices { Notices(center: center, defaults: defaults, calendar: calendar) }

    func notice(_ id: String = "a") -> Notice {
        Notice(id: id, title: "Title", body: "Body", target: "aurore/prod/stripe")
    }

    @Test func nothingIsAskedNorSentUntilASubjectIsOn() async {
        let notices = notices()
        #expect(!notices.isOn(.changes))
        await notices.refresh()
        #expect(await !notices.send(notice(), about: .changes))
        #expect(center.timesAsked == 0)
        #expect(center.posted.isEmpty)
        #expect(!notices.isBlocked)
    }

    @Test func turningASubjectOnAsksOnceAndIsRemembered() async {
        let first = notices()
        await first.set(.changes, on: true)
        await first.set(.other, on: true)
        #expect(center.timesAsked == 1)
        await first.set(.other, on: false)

        let next = notices()
        #expect(next.isOn(.changes))
        #expect(!next.isOn(.other))
        #expect(await next.send(notice(), about: .changes))
        #expect(await !next.send(notice(), about: .other))
        #expect(center.posted == [notice()])
        #expect(center.timesAsked == 1)
    }

    @Test func aRefusalLeavesItOff() async {
        center.answer = .denied
        let notices = notices()
        await notices.set(.changes, on: true)
        #expect(!notices.isOn(.changes))
        #expect(notices.isBlocked)
        // Allowed later in System Settings: the switch works, nothing is asked again.
        center.change(to: .granted)
        await notices.set(.changes, on: true)
        #expect(notices.isOn(.changes))
        #expect(!notices.isBlocked)
        #expect(center.timesAsked == 1)
    }

    @Test func onceADayByNotice() async {
        let notices = notices()
        await notices.set(.changes, on: true)
        func send(_ id: String, after hours: Double) async -> Bool {
            await notices.send(notice(id), about: .changes, oncePerDay: true, now: noon + hours * 3600)
        }
        #expect(await send("a", after: 0))
        #expect(await !send("a", after: 11))
        #expect(await send("b", after: 11))
        // Midnight passed: another day, though not 24 hours.
        #expect(await send("a", after: 13))
        #expect(notices.lastSent("a") == noon + 13 * 3600)
        // Without the limit, each one is sent.
        #expect(await notices.send(notice("a"), about: .changes, now: noon + 13 * 3600))
        #expect(center.posted.map(\.id) == ["a", "b", "a", "a"])

        // Remembered by the next launch.
        let next = self.notices()
        #expect(await !next.send(notice("a"), about: .changes, oncePerDay: true, now: noon + 14 * 3600))
    }

    @Test func twoCallsAtOnceSendOne() async {
        let notices = notices()
        await notices.set(.changes, on: true)
        async let first = notices.send(notice(), about: .changes, oncePerDay: true, now: noon)
        async let second = notices.send(notice(), about: .changes, oncePerDay: true, now: noon)
        let sent = await [first, second]
        #expect(sent.count { $0 } == 1)
        #expect(center.posted.count == 1)
    }

    @Test func whatWasNotShownCanBeSentAgain() async {
        let notices = notices()
        await notices.set(.changes, on: true)
        center.failure = CancellationError()
        #expect(await !notices.send(notice(), about: .changes, oncePerDay: true, now: noon))
        center.change(to: .denied)
        #expect(await !notices.send(notice(), about: .changes, oncePerDay: true, now: noon))
        #expect(notices.isBlocked)
        center.change(to: .granted)
        #expect(await notices.send(notice(), about: .changes, oncePerDay: true, now: noon))
    }

    @Test func aClickGivesTheTarget() async {
        let notices = notices()
        var opened: [String] = []
        notices.onOpen = { opened.append($0) }
        center.onOpen?("aurore/prod/stripe")
        #expect(opened == ["aurore/prod/stripe"])
    }

    @Test func theMemoryDoesNotGrowForever() async {
        let notices = notices()
        await notices.set(.changes, on: true)
        await notices.send(notice("old"), about: .changes, now: noon)
        await notices.send(notice("new"), about: .changes, now: noon + 500 * 24 * 3600)
        #expect(notices.lastSent("old") == nil)
        #expect(notices.lastSent("new") != nil)
    }
}
