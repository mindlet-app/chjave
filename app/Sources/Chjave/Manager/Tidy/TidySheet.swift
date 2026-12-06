import SwiftUI

/// `⌘⇧T`: what leaves the Mac, then the plan, one move at a time. Nothing
/// moves without `↵`, and each move is its own commit.
struct TidySheet: View {
    let model: ManagerModel
    let tidy: TidyModel

    var body: some View {
        SheetFrame(kicker: .tidyKicker, title: title, width: 820) {
            switch tidy.step {
            case .consent, .failed: consent
            case .asking: asking
            case .plan: plan
            }
        } info: {
            info
        } buttons: {
            buttons
        }
    }

    private var title: Text {
        switch tidy.step {
        case .consent: Text(.tidyTitleConsent)
        case .asking: Text(.tidyTitleAsking(provider: tidy.provider))
        case .failed: Text(.tidyTitleFailed)
        case .plan: tidy.lines.isEmpty ? Text(.tidyTitleEmpty) : Text(.tidyTitlePlan(count: tidy.lines.count))
        }
    }

    // MARK: What leaves the Mac

    private var consent: some View {
        VStack(alignment: .leading, spacing: 18) {
            Text(.tidyIntro(count: tidy.entries.count))
                .font(Theme.sans(14.5))
                .foregroundStyle(Color.ink)
                .fixedSize(horizontal: false, vertical: true)
            VStack(alignment: .leading, spacing: 10) {
                SystemLabel(.tidySent(provider: tidy.provider))
                sent(.Icons.check, Text(.tidySentNames(count: tidy.entries.count)))
                if !tidy.sharedFolders.isEmpty {
                    sent(
                        .Icons.check,
                        Text(.tidySentShared(folders: ListFormatter.localizedString(byJoining: tidy.sharedFolders.map { $0 + "/" }))))
                }
                sent(.Icons.x, Text(.tidySentNever))
            }
            .padding(.horizontal, 18)
            .padding(.vertical, 14)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(Color.surface)
            .border(Color.hairline, width: 1)
            if let failure = tidy.failure {
                Banner(failure)
            }
        }
    }

    private func sent(_ icon: ImageResource, _ text: Text) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 10) {
            Icon(icon, size: 13).foregroundStyle(Color.ink).alignmentGuide(.firstTextBaseline) { $0[.bottom] - 2 }
            text.font(Theme.sans(13.5)).foregroundStyle(Color.ink).fixedSize(horizontal: false, vertical: true)
        }
    }

    private var asking: some View {
        HStack(spacing: 12) {
            ProgressView().controlSize(.small)
            Text(.tidyAskingDetail(count: tidy.entries.count))
                .font(Theme.sans(14))
                .foregroundStyle(Color.secondaryInk)
        }
        .padding(.vertical, 6)
    }

    // MARK: The plan

    private var plan: some View {
        VStack(alignment: .leading, spacing: 14) {
            if !tidy.summary.isEmpty {
                Text(verbatim: tidy.summary)
                    .font(Theme.sans(14.5))
                    .foregroundStyle(Color.ink)
                    .fixedSize(horizontal: false, vertical: true)
            }
            if !tidy.lines.isEmpty {
                VStack(alignment: .leading, spacing: 0) {
                    SystemLabel(verbatim: counts, color: .ink).padding(.bottom, 7)
                    Rule(strong: true)
                    ScrollViewReader { proxy in
                        // Scrolls only when the plan is longer than the room.
                        Group {
                            if tidy.lines.count <= 6 {
                                rows
                            } else {
                                ScrollView { rows }.scrollIndicators(.automatic).frame(height: 430)
                            }
                        }
                        .onChange(of: tidy.focus) { _, focus in
                            if tidy.lines.indices.contains(focus) {
                                withAnimation(.easeOut(duration: 0.12)) { proxy.scrollTo(tidy.lines[focus].id) }
                            }
                        }
                    }
                }
            }
        }
    }

    private var rows: some View {
        VStack(spacing: 0) {
            ForEach(Array(tidy.lines.enumerated()), id: \.element.id) { index, line in
                MoveRow(line: line, number: index + 1, isFocused: index == tidy.focus) {
                    tidy.setFocus(index)
                    model.acceptMove()
                } skip: {
                    tidy.setFocus(index)
                    model.skipMove()
                }
                .id(line.id)
                .contentShape(Rectangle())
                .onTapGesture { tidy.setFocus(index) }
            }
        }
    }

    /// "6 PROPOSED · 2 DONE · 1 SKIPPED".
    private var counts: String {
        var parts: [String] = []
        if tidy.leftCount > 0 { parts.append(String(localized: .tidyCountLeft(count: tidy.leftCount))) }
        if tidy.doneCount > 0 { parts.append(String(localized: .tidyCountDone(count: tidy.doneCount))) }
        if tidy.skippedCount > 0 { parts.append(String(localized: .tidyCountSkipped(count: tidy.skippedCount))) }
        return parts.joined(separator: " · ")
    }

    // MARK: Footer

    @ViewBuilder private var info: some View {
        switch tidy.step {
        case .plan where !tidy.lines.isEmpty:
            Text(.tidyInfoPlan).font(Theme.sans(12.5)).foregroundStyle(Color.secondaryInk)
        default:
            Text(.tidyInfoModel(model: tidy.modelName)).font(Theme.sans(12.5)).foregroundStyle(Color.secondaryInk)
        }
    }

    @ViewBuilder private var buttons: some View {
        switch tidy.step {
        case .consent, .failed:
            if !tidy.isReady {
                ActionButton(title: .tidyOpenSettings, kind: .secondary) {
                    model.closeTidy()
                    model.openSettings(.assistant)
                }
            }
            ActionButton(title: .editCancel, kind: .secondary, key: "ESC") { model.closeTidy() }
            ActionButton(title: tidy.step == .failed ? .tidyRetry : .tidyAsk, key: "↵") { model.askTidyPlan() }
                .disabled(!tidy.canAsk)
        case .asking:
            ActionButton(title: .editCancel, kind: .secondary, key: "ESC") { model.closeTidy() }
        case .plan:
            if tidy.isFinished {
                ActionButton(title: .tidyClose, key: "↵") { model.closeTidy() }
            } else {
                ActionButton(title: .tidyClose, kind: .secondary, key: "ESC") { model.closeTidy() }
                    .disabled(tidy.isMoving)
            }
        }
    }
}

/// One move: where the entry is, where it would go, why, and who it
/// changes for. The focused one carries the two keys.
private struct MoveRow: View {
    let line: TidyModel.Line
    let number: Int
    let isFocused: Bool
    let accept: () -> Void
    let skip: () -> Void

    var body: some View {
        let isDecided = line.state == .done || line.state == .skipped
        VStack(spacing: 0) {
            HStack(alignment: .top, spacing: 14) {
                status.frame(width: 22, height: 22).padding(.top, 1)
                VStack(alignment: .leading, spacing: 4) {
                    HStack(spacing: 8) {
                        Text(verbatim: line.move.from)
                            .font(Theme.mono(13, weight: .regular))
                            .foregroundStyle(Color.secondaryInk)
                            .strikethrough(line.state == .done, color: Color.secondaryInk)
                        Icon(.Icons.right, size: 12).foregroundStyle(Color.secondaryInk)
                        Text(verbatim: line.move.to)
                            .font(Theme.mono(13, weight: .semibold))
                            .foregroundStyle(line.state == .skipped ? Color.secondaryInk : Color.ink)
                            .strikethrough(line.state == .skipped, color: Color.secondaryInk)
                    }
                    .lineLimit(1)
                    if !line.move.reason.isEmpty {
                        Text(verbatim: line.move.reason)
                            .font(Theme.sans(13))
                            .foregroundStyle(Color.secondaryInk)
                            .fixedSize(horizontal: false, vertical: true)
                    }
                    if !line.newReaders.isEmpty {
                        readers(Text(.tidyNewReaders(names: ListFormatter.localizedString(byJoining: line.newReaders))), warn: true)
                    }
                    if !line.lostReaders.isEmpty {
                        readers(Text(.tidyLostReaders(names: ListFormatter.localizedString(byJoining: line.lostReaders))), warn: false)
                    }
                    if case .failed(let reason) = line.state {
                        readers(Text(verbatim: reason), warn: true)
                    }
                }
                .opacity(isDecided && !isFocused ? 0.6 : 1)
                Spacer(minLength: 12)
                trailing
            }
            .padding(.horizontal, 12)
            .padding(.vertical, 12)
            .background(isFocused ? Color.surface : Color.clear)
            .overlay(alignment: .leading) {
                if isFocused { Rectangle().fill(Color.highlight).frame(width: 3) }
            }
            Rule()
        }
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(isFocused ? .isSelected : [])
    }

    @ViewBuilder private var status: some View {
        switch line.state {
        case .done:
            ZStack {
                Rectangle().fill(Color.inverse)
                Icon(.Icons.check, size: 12).foregroundStyle(Color.onInverse)
            }
        case .moving:
            ProgressView().controlSize(.mini)
        case .failed:
            Icon(.Icons.warn, size: 14).foregroundStyle(Color.danger)
        case .pending, .skipped:
            Text(verbatim: "\(number)")
                .font(Theme.mono(11, weight: .semibold))
                .foregroundStyle(Color.secondaryInk)
                .frame(width: 22, height: 22)
                .border(Color.hairline, width: 1)
        }
    }

    @ViewBuilder private var trailing: some View {
        switch line.state {
        case .pending where isFocused:
            HStack(spacing: 8) {
                ActionButton(title: .tidySkip, kind: .secondary, size: .small, key: "⌫", action: skip)
                ActionButton(title: .tidyMove, size: .small, key: "↵", action: accept)
            }
        case .done: SystemLabel(.tidyStateDone)
        case .skipped: SystemLabel(.tidyStateSkipped)
        case .moving: SystemLabel(.tidyStateMoving)
        default: EmptyView()
        }
    }

    private func readers(_ text: Text, warn: Bool) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 8) {
            if warn { Rectangle().fill(Color.warning).frame(width: 8, height: 8) }
            text.font(Theme.sans(13, weight: .medium)).foregroundStyle(Color.ink)
                .fixedSize(horizontal: false, vertical: true)
        }
        .padding(.top, 2)
    }
}
