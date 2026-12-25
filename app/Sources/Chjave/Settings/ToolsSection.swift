import SwiftUI

/// The command `chjave` in the terminal, and the browsers. Each line says
/// how things stand, then offers the one thing to do about it.
struct ToolsSection: View {
    let tools: ToolsModel

    @State private var hasCopied = false

    var body: some View {
        Group {
            if let state = tools.state {
                // Said once, above: no button would do anything.
                if state.isPassing, tools.failure == nil {
                    Banner(
                        text: Text(.settingsToolsPassingTitle).fontWeight(.semibold) + Text(verbatim: " ")
                            + Text(.settingsToolsPassingDetail), kind: .warning
                    )
                    .padding(.vertical, 10)
                }
                if let failure = tools.failure {
                    Banner(failure).padding(.vertical, 10)
                }
                command(state)
                browsers(state)
            } else if let failure = tools.failure {
                Banner(failure).padding(.vertical, 10)
            } else {
                SettingRow(title: .settingsToolsCommandTitle, detail: Text(.settingsToolsLooking))
                SettingRow(title: .settingsToolsBrowsersTitle, detail: Text(.settingsToolsLooking), isLast: true)
            }
        }
        .task { await tools.refresh() }
    }

    private func ask(_ request: ToolsModel.Request) {
        Task { await tools.ask(request) }
    }

    // MARK: The command

    @ViewBuilder
    private func command(_ state: ToolsModel.State) -> some View {
        let command = state.command
        SettingRow(title: .settingsToolsCommandTitle, detail: Text(detail(of: command))) {
            HStack(spacing: 12) {
                if command.link != nil {
                    Value(text: state.version, quiet: true)
                    ActionButton(title: .settingsToolsRemove, kind: .danger, size: .small) { ask(.unlink) }
                } else if let other = command.other {
                    Value(text: other.version ?? "", quiet: true)
                } else {
                    ActionButton(title: .settingsToolsInstall, kind: .secondary, size: .small) { ask(.link) }
                        .disabled(state.isPassing)
                }
            }
            .disabled(tools.isWorking)
        }
        if command.link != nil, !command.inPath {
            SettingRow(
                title: .settingsToolsPathTitle, detail: Text(.settingsToolsPathDetail(file: command.pathFile))
            ) {
                HStack(spacing: 12) {
                    Value(text: command.pathLine)
                    ActionButton(
                        title: hasCopied ? .settingsToolsCopied : .settingsToolsCopy, kind: .secondary, size: .small,
                        icon: .Icons.copy
                    ) { copy(command.pathLine) }
                }
                // The line is there to be read whole: the sentence gives way.
                .fixedSize()
            }
        }
    }

    private func detail(of command: ToolsModel.State.Command) -> LocalizedStringResource {
        let other = command.other.map { Formats.tilde($0.path) }
        if let link = command.link.map(Formats.tilde) {
            return other.map { .settingsToolsCommandHidden(link: link, other: $0) }
                ?? .settingsToolsCommandOn(link: link)
        }
        return other.map { .settingsToolsCommandTheirs(path: $0) }
            ?? .settingsToolsCommandOff(folder: Formats.tilde(command.folder))
    }

    private func copy(_ line: String) {
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(line, forType: .string)
        hasCopied = true
        Task {
            try? await Task.sleep(for: .seconds(2))
            hasCopied = false
        }
    }

    // MARK: The browsers

    @ViewBuilder
    private func browsers(_ state: ToolsModel.State) -> some View {
        let ready = state.browsers.filter { $0.state == .on }
        SettingRow(
            title: .settingsToolsBrowsersTitle,
            detail: state.browsers.isEmpty ? Text(.settingsToolsBrowsersNone) : nil,
            info: .settingsToolsBrowsersDetail,
            isLast: state.browsers.isEmpty)
        ForEach(state.browsers) { browser in
            SettingRow(
                title: .verbatim(browser.name), detail: Text(detail(of: browser)),
                isLast: ready.isEmpty && browser == state.browsers.last
            ) {
                HStack(spacing: 12) {
                    if browser.state != .on {
                        ActionButton(
                            title: browser.state == .broken ? .settingsToolsRepair : .settingsToolsInstall,
                            kind: .secondary, size: .small
                        ) { ask(.install(browser: browser.id)) }
                        .disabled(state.isPassing)
                    }
                    if browser.state != .off {
                        ActionButton(title: .settingsToolsRemove, kind: .danger, size: .small) {
                            ask(.uninstall(browser: browser.id))
                        }
                    }
                }
                .disabled(tools.isWorking)
            }
        }
        // The part no app can do in the place of the person.
        if !ready.isEmpty, state.extension.isCopied {
            SettingRow(title: .settingsToolsExtensionTitle, detail: Text(.settingsToolsExtensionDetail)) {
                ActionButton(title: .settingsToolsExtensionShow, kind: .secondary, size: .small, icon: .Icons.folder) {
                    tools.showExtension()
                }
            }
            VStack(alignment: .leading, spacing: 8) {
                step(1, .settingsToolsExtensionStepPage(page: ready.map(\.page).unique.formatted(.list(type: .or))))
                step(2, .settingsToolsExtensionStepLoad)
                step(3, .settingsToolsExtensionStepUse)
            }
            .padding(.vertical, 14)
            .frame(maxWidth: .infinity, alignment: .leading)
        }
    }

    private func detail(of browser: ToolsModel.State.Browser) -> LocalizedStringResource {
        let other = browser.other.map(Formats.tilde)
        return switch browser.state {
        case .off: .settingsToolsBrowserOff
        case .on: other.map { .settingsToolsBrowserOther(program: $0) } ?? .settingsToolsBrowserOn
        case .broken: other.map { .settingsToolsBrowserGone(program: $0) } ?? .settingsToolsBrowserBroken
        }
    }

    private func step(_ number: Int, _ text: LocalizedStringResource) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 10) {
            Text(verbatim: "\(number)")
                .font(Theme.mono(12.5))
                .foregroundStyle(Color.secondaryInk)
            Text(text)
                .font(Theme.sans(13))
                .foregroundStyle(Color.ink)
                .textSelection(.enabled)
                .fixedSize(horizontal: false, vertical: true)
        }
        .accessibilityElement(children: .combine)
    }
}

extension [String] {
    /// Each one once, in the same order.
    fileprivate var unique: [String] {
        reduce(into: []) { if !$0.contains($1) { $0.append($1) } }
    }
}
