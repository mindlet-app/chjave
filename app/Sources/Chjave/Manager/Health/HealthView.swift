import SwiftUI

/// The health of the store, in place of the list and the detail: the
/// points to look at, the most serious first, then what is fine.
struct HealthView: View {
    let model: ManagerModel

    private var health: HealthModel { model.health }

    var body: some View {
        let points = health.points
        VStack(spacing: 0) {
            DetailHead(kicker: Text(.healthKicker), title: title(points.count), detail: detail) {
                ActionButton(title: .healthAnalyze, kind: .secondary, size: .small, key: "⌘R") {
                    Task { await health.analyze() }
                }
                .disabled(health.isAnalyzing)
            }
            ScrollViewReader { proxy in
                ScrollView {
                    VStack(spacing: 0) {
                        if let failure = health.failure {
                            Banner(failure).padding(.horizontal, 24).padding(.vertical, 16)
                        }
                        if !points.isEmpty {
                            title(.healthToDo) { legend }
                            ForEach(Array(points.enumerated()), id: \.element.id) { index, point in
                                PointRow(point: point, isSelected: index == health.selection) {
                                    health.select(index)
                                    model.act(on: point)
                                }
                                .id(point.id)
                                .contentShape(Rectangle())
                                .onTapGesture { health.select(index) }
                            }
                        }
                        if health.audit == nil, !health.isAnalyzing {
                            notAnalyzed
                        }
                        let facts = health.facts
                        if !facts.isEmpty {
                            title(.healthRest) { EmptyView() }
                            ForEach(facts) { FactRow(fact: $0) }
                        }
                    }
                }
                .scrollIndicators(.never)
                .onChange(of: health.selection) { _, selection in
                    if points.indices.contains(selection) { proxy.scrollTo(points[selection].id) }
                }
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .top)
    }

    private func title(_ count: Int) -> String {
        if health.isAnalyzing, health.audit == nil { return String(localized: .healthAnalyzingTitle) }
        return count == 0 ? String(localized: .healthAllFine) : String(localized: .healthPointsTitle(count: count))
    }

    private var detail: LocalizedStringResource {
        if health.isAnalyzing { return .healthAnalyzingDetail }
        guard let at = health.analyzedAt else { return .healthNotAnalyzedDetail }
        return .healthAnalyzedDetail(when: Formats.moment(at))
    }

    private var notAnalyzed: some View {
        HStack(spacing: 12) {
            Icon(.Icons.info, size: 14).foregroundStyle(Color.secondaryInk)
            Text(.healthNotAnalyzed)
                .font(Theme.sans(13.5))
                .foregroundStyle(Color.secondaryInk)
                .fixedSize(horizontal: false, vertical: true)
            Spacer(minLength: 12)
            KeyHintButton(key: "⌘R", label: .healthAnalyzeShort) { Task { await health.analyze() } }
        }
        .padding(.leading, 28)
        .padding(.trailing, 24)
        .padding(.vertical, 14)
        .overlay(alignment: .bottom) { Rule() }
    }

    private var legend: some View {
        HStack(spacing: 6) {
            Rectangle().fill(Color.danger).frame(width: 8, height: 8)
            SystemLabel(.healthSeverityCritical)
            Color.clear.frame(width: 6, height: 1)
            Rectangle().fill(Color.warning).frame(width: 8, height: 8)
            SystemLabel(.healthSeverityTodo)
            Color.clear.frame(width: 6, height: 1)
            Rectangle().strokeBorder(Color.ink, lineWidth: 1).frame(width: 8, height: 8)
            SystemLabel(.healthSeverityTip)
        }
    }

    private func title(_ text: LocalizedStringResource, @ViewBuilder trailing: () -> some View) -> some View {
        VStack(spacing: 0) {
            HStack {
                SystemLabel(text, color: .ink)
                Spacer(minLength: 12)
                trailing()
            }
            .padding(.leading, 28)
            .padding(.trailing, 24)
            .padding(.top, 14)
            .padding(.bottom, 7)
            Rule()
        }
    }
}

/// One point: how serious, what, why, and the button that settles it.
private struct PointRow: View {
    let point: HealthModel.Point
    let isSelected: Bool
    let act: () -> Void

    var body: some View {
        let ink = isSelected ? Color.onHighlight : Color.ink
        let quiet = isSelected ? Color.onHighlight : Color.secondaryInk
        VStack(spacing: 0) {
            HStack(spacing: 16) {
                mark(ink)
                VStack(alignment: .leading, spacing: 2) {
                    Text(verbatim: point.title)
                        .font(Theme.sans(14.5, weight: .semibold))
                        .foregroundStyle(ink)
                    Text(verbatim: point.detail)
                        .font(Theme.sans(13))
                        .foregroundStyle(quiet)
                        .lineLimit(2)
                        .fixedSize(horizontal: false, vertical: true)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                if let button = point.button {
                    ActionButton(
                        title: button, kind: isSelected ? .primary : .secondary,
                        size: .small, key: isSelected ? "↵" : nil, action: act)
                }
            }
            .padding(.leading, 28)
            .padding(.trailing, 24)
            .padding(.vertical, 11)
            .background(isSelected ? Color.highlight : Color.clear)
            Rule()
        }
        .accessibilityElement(children: .contain)
        .accessibilityAddTraits(isSelected ? .isSelected : [])
    }

    @ViewBuilder
    private func mark(_ ink: Color) -> some View {
        switch point.severity {
        case .critical: Rectangle().fill(Color.danger).frame(width: 10, height: 10)
        case .todo: Rectangle().fill(Color.warning).frame(width: 10, height: 10)
        case .tip: Rectangle().strokeBorder(ink, lineWidth: 1).frame(width: 10, height: 10)
        }
    }
}

/// What is fine, or was not checked.
private struct FactRow: View {
    let fact: HealthModel.Fact

    var body: some View {
        let muted = fact.kind == .notChecked
        VStack(spacing: 0) {
            HStack(spacing: 12) {
                Icon(muted ? .Icons.info : .Icons.check, size: 14)
                    .foregroundStyle(muted ? Color.secondaryInk : Color.ink)
                Text(verbatim: fact.title)
                    .font(Theme.sans(13.5))
                    .foregroundStyle(muted ? Color.secondaryInk : Color.ink)
                Spacer(minLength: 12)
                SystemLabel(verbatim: fact.detail)
            }
            .padding(.leading, 28)
            .padding(.trailing, 24)
            .padding(.vertical, 9)
            Rule()
        }
    }
}
