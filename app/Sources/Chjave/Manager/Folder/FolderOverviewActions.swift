import AppKit
import ChjaveCore
import ChjaveKit

/// What the lines of a folder do.
extension ManagerModel {
    /// `↵`, or a click: goes to what the line names.
    func open(_ line: FolderLine?) {
        guard let line, let overview = folderDetail?.overview else { return }
        switch line {
        case .entry(let path): select(path)
        case .place(let folder): section = .folder(folder)
        case .change: overview.changedEntry.map { select($0) }
        case .person: break
        }
    }

    /// The entry under the cursor of the folder, when its website is known.
    var folderSite: Entry? {
        guard let folderDetail, case .entry(let path) = folderDetail.selectedLine,
            let entry = folderDetail.overview.entry(path), entry.website != nil
        else { return nil }
        return entry
    }

    /// `⌘O` on a line: opens the website of that entry. Chjave only keeps
    /// the name of the site, so the page itself is read from the entry, this
    /// one alone; if it cannot be, the site opens on its first page.
    func openSite(of entry: Entry) {
        Task {
            let address: String?
            do { address = try await read(entry.path).url?.nonBlank } catch is Locked { return } catch { address = nil }
            open(address: address ?? entry.website ?? "")
        }
    }
}
