import AppKit
import ChjaveCore
import SwiftUI
import UniformTypeIdentifiers
import Vision

/// The two-factor code of an entry, as the person gives it: the
/// `otpauth://` address, the secret printed under the QR code, or the QR
/// code itself, captured on screen. The QR code is read on the Mac, by
/// Vision: no picture leaves it, and no permission to record the screen is
/// needed, since the person makes the capture.
enum TwoFactor {
    /// The address for what was typed: kept as it is, or built from the
    /// secret alone and named after the entry. Nil when empty or not valid.
    static func address(_ text: String, entryPath: String) -> String? {
        guard let text = text.nonBlank else { return nil }
        let name = entryPath.split(separator: "/").last.map(String.init) ?? ""
        return try? otpAddress(text: text, issuer: name)
    }

    /// What a picture held.
    enum Reading: Equatable {
        /// The address of one account.
        case address(String)
        /// What to say instead.
        case problem(LocalizedStringResource)
    }

    /// Reads the QR code of a picture.
    static func read(_ image: CGImage) async -> Reading {
        let payloads = await Task.detached(priority: .userInitiated) { () -> [String] in
            let request = VNDetectBarcodesRequest()
            request.symbologies = [.qr]
            try? VNImageRequestHandler(cgImage: image).perform([request])
            return (request.results ?? []).compactMap(\.payloadStringValue)
        }.value
        guard !payloads.isEmpty else { return .problem(.otpQrNone) }
        if let found = payloads.first(where: { $0.hasPrefix("otpauth://") && address($0, entryPath: "") != nil }) {
            return .address(found)
        }
        if payloads.contains(where: { $0.hasPrefix("otpauth-migration://") }) { return .problem(.otpQrMigration) }
        return .problem(.otpQrOther)
    }

    /// The picture on the clipboard: a capture (`⌃⇧⌘4`), an image copied
    /// from a page, or an image file copied in the Finder. A copied text
    /// always wins: it is pasted as text.
    static func clipboardImage(_ pasteboard: NSPasteboard = .general) -> CGImage? {
        if let url = (pasteboard.readObjects(forClasses: [NSURL.self], options: [.urlReadingFileURLsOnly: true]) as? [URL])?
            .first, let image = image(at: url)
        {
            return image
        }
        guard pasteboard.string(forType: .string) == nil,
            let picture = pasteboard.readObjects(forClasses: [NSImage.self])?.first as? NSImage
        else { return nil }
        return picture.cgImage(forProposedRect: nil, context: nil, hints: nil)
    }

    /// The picture of an image file, dropped or copied.
    static func image(at url: URL) -> CGImage? {
        guard url.isFileURL, let type = UTType(filenameExtension: url.pathExtension), type.conforms(to: .image),
            let source = CGImageSourceCreateWithURL(url as CFURL, nil)
        else { return nil }
        return CGImageSourceCreateImageAtIndex(source, 0, nil)
    }
}

/// The field of the two-factor code, in both forms: the text, a button
/// for a QR code on the clipboard, a file to drop, and once it is valid,
/// the code it gives right now, to type in the site that asks for it.
struct TwoFactorField<ID: Hashable>: View {
    let label: LocalizedStringResource
    @Binding var text: String
    /// What the text gives. Nil while it is empty or not valid.
    let address: String?
    /// Why the last picture gave nothing.
    let problem: LocalizedStringResource?
    let id: ID
    var focus: FocusState<ID?>.Binding
    /// Reads the QR code on the clipboard.
    let paste: () -> Void
    /// Reads the QR code of a dropped picture.
    let drop: (CGImage) -> Void

    @State private var isTargeted = false

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Field(
                label: label, text: $text, prompt: String(localized: .otpPrompt), mono: true, error: error,
                help: address == nil && error == nil ? .editOtpHelp : nil, id: id, focus: focus
            ) {
                if text.isEmpty {
                    Button(action: paste) {
                        HStack(spacing: 6) {
                            Icon(.Icons.qr, size: 13)
                            SystemLabel(.otpPasteQr, color: .ink)
                        }
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(PressedStyle())
                    .help(Text(.otpPasteQrHelp))
                }
            }
            .overlay { if isTargeted { Rectangle().strokeBorder(Color.highlight, lineWidth: 2) } }
            .dropDestination(for: URL.self) { urls, _ in
                guard let image = urls.lazy.compactMap(TwoFactor.image(at:)).first else { return false }
                drop(image)
                return true
            } isTargeted: { isTargeted = $0 }
            if let address {
                OtpPreview(address: address)
            }
        }
    }

    private var error: LocalizedStringResource? {
        if let problem { return problem }
        return text.nonBlank != nil && address == nil ? .editOtpInvalid : nil
    }
}

/// The code an address gives now, and for how long: what the site asks
/// for to finish turning two-factor codes on.
struct OtpPreview: View {
    let address: String

    var body: some View {
        TimelineView(.periodic(from: .now, by: 1)) { timeline in
            if let code = try? otpCode(uri: address, unixSeconds: UInt64(timeline.date.timeIntervalSince1970)) {
                HStack(spacing: 10) {
                    Icon(.Icons.check, size: 13).foregroundStyle(Color.ink)
                    Text(code.issuer?.nonBlank.map { .otpPreviewIssuer(issuer: $0) } ?? .otpPreview)
                        .font(Theme.sans(13))
                        .foregroundStyle(Color.ink)
                        .lineLimit(1)
                        .truncationMode(.middle)
                    Text(verbatim: Formats.code(code.code))
                        .font(Theme.mono(15, weight: .semibold))
                        .foregroundStyle(Color.ink)
                        .textSelection(.enabled)
                        .fixedSize()
                    SystemLabel(.detailOtpChanges(seconds: Int(code.remaining))).fixedSize()
                    Spacer(minLength: 0)
                }
                .accessibilityElement(children: .combine)
            }
        }
    }
}
