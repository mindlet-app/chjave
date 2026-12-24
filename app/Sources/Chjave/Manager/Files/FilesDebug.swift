#if DEBUG
    import AppKit
    import ChjaveCore
    import Quartz

    /// Lets a script go through the files of an entry: it cannot use the
    /// system's panels, nor drop anything.
    @MainActor
    enum FilesDebug {
        static func register(_ model: ManagerModel) {
            // "files-add:/a/x.pdf|/a/y.p8", as if dropped on the entry.
            DebugDriver.commands["files-add"] = { paths in
                model.addFiles(paths.split(separator: "|").map { URL(filePath: String($0)) })
            }
            // "files-name:0=other.pdf" and "files-replace:0", in the sheet.
            DebugDriver.commands["files-name"] = { text in
                let parts = text.split(separator: "=", maxSplits: 1).map(String.init)
                if case .file(.add(let add)) = model.sheet, parts.count == 2, let index = Int(parts[0]) {
                    add.items[index].name = parts[1]
                } else if case .file(.rename(let rename)) = model.sheet {
                    rename.newName = text
                }
            }
            DebugDriver.commands["files-replace"] = { index in
                if case .file(.add(let add)) = model.sheet, let index = Int(index) { add.items[index].replaces.toggle() }
            }
            DebugDriver.commands["files-select"] = { model.files.select($0.isEmpty ? nil : $0) }
            DebugDriver.commands["files-save"] = { path in
                if let file = model.activeFile { model.files.save(file, to: URL(filePath: path)) }
            }
            DebugDriver.commands["files-target"] = { model.files.isTargeted = $0 == "on" }
            DebugDriver.commands["files-preview"] = { _ in model.files.closePreview() }
            DebugDriver.facts["files"] = {
                var facts: [String: Any] = [
                    "entry": model.files.entry ?? "", "selection": model.activeFile?.name ?? "",
                    "files": model.files.files.map { "\($0.name) \($0.author ?? "?")" },
                    "working": model.files.isWorking,
                    "failure": model.files.failure.map { String(localized: $0.title) } ?? "",
                    "preview": model.files.preview?.path(percentEncoded: false) ?? "",
                    "panel": QLPreviewPanel.sharedPreviewPanelExists() && QLPreviewPanel.shared().isVisible,
                    "versions": model.detail.versions.count,
                    "deletedFile": model.journal.deletedFile?.name ?? "",
                ]
                if case .file(.add(let add)) = model.sheet {
                    facts["add"] = add.items.map {
                        "\($0.name) -> \(add.finalName(of: $0)) \(add.problem(of: $0).map { "\($0)" } ?? "ok")"
                    }
                    facts["canAdd"] = add.canAdd
                    facts["addFailure"] = add.failure.map { String(localized: $0.title) } ?? ""
                }
                return facts
            }
        }
    }
#endif
