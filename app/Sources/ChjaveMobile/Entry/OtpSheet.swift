import ChjaveCore
import PhotosUI
import SwiftUI
import Vision

/// Adding a 2FA code: the QR code the site shows, read by the camera or
/// from a screenshot, or the key typed by hand. Before it is added, the
/// code it computes is shown: the one the site asks for to confirm.
struct OtpSheet: View {
    @Environment(\.dismiss) private var dismiss
    /// The entry it goes to, when it already has a name.
    let destination: String?
    let add: (String) -> Void

    init(destination: String?, site: String = "", add: @escaping (String) -> Void) {
        self.destination = destination
        self.add = add
        _issuer = State(initialValue: site)
    }

    @State private var found: String?
    @State private var failure: String?
    @State private var photo: PhotosPickerItem?
    @State private var isTyping = false
    @State private var typedKey = ""
    @State private var issuer = ""

    var body: some View {
        NavigationStack {
            VStack(spacing: 0) {
                if let found, let code = try? otpCode(uri: found, unixSeconds: VaultModel.now) {
                    recognized(found, code)
                } else if isTyping || !QRScanner.isAvailable {
                    typing
                } else {
                    camera
                }
            }
            .background(Color.paper)
            .navigationTitle("Add a 2FA code")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Cancel", role: .cancel) { dismiss() }
                }
            }
            .onChange(of: photo) {
                guard let photo else { return }
                Task { await read(photo) }
            }
        }
        .presentationDetents([.large])
    }

    // MARK: The three ways

    private var camera: some View {
        VStack(spacing: 0) {
            QRScanner { payload in
                take(payload)
            }
            .overlay(alignment: .bottom) {
                Text("Point at the QR code the site shows.")
                    .font(.inter(15))
                    .foregroundStyle(.white)
                    .padding(.horizontal, 14)
                    .padding(.vertical, 8)
                    .background(.black.opacity(0.55))
                    .padding(.bottom, 20)
            }
            .ignoresSafeArea(edges: .horizontal)
            others
        }
    }

    private var typing: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 18) {
                Text("Type the key the site gives under its QR code, or paste the whole otpauth:// address.")
                    .font(.inter(16))
                    .foregroundStyle(.secondaryInk)
                    .fixedSize(horizontal: false, vertical: true)
                SetupField(label: "Key", prompt: "JBSW Y3DP EHPK 3PXP", text: $typedKey)
                SetupField(label: "Site", prompt: "GitHub", text: $issuer)
                if let failure {
                    Notice(text: failure, kind: .danger)
                }
                Button("Check the key") {
                    take(typedKey, issuer: issuer)
                }
                .buttonStyle(.chjave)
                .disabled(typedKey.trimmingCharacters(in: .whitespaces).isEmpty)
                others
            }
            .padding(20)
        }
    }

    /// The other ways, under the one in use.
    private var others: some View {
        VStack(spacing: 4) {
            if let failure, !isTyping, QRScanner.isAvailable {
                Text(failure)
                    .font(.inter(15))
                    .foregroundStyle(.danger)
                    .multilineTextAlignment(.center)
                    .padding(.top, 12)
            }
            PhotosPicker(selection: $photo, matching: .screenshots) {
                Text("Read it from a screenshot")
            }
            .buttonStyle(.textLink)
            if QRScanner.isAvailable {
                Button(isTyping ? "Scan with the camera" : "Type the key by hand") {
                    failure = nil
                    isTyping.toggle()
                }
                .buttonStyle(.textLink)
            }
        }
        .frame(maxWidth: .infinity)
        .padding(.vertical, 12)
    }

    // MARK: Recognized

    private func recognized(_ uri: String, _ first: OtpCode) -> some View {
        VStack(alignment: .leading, spacing: 16) {
            SystemLabel("Recognized")
            Text(verbatim: Field.otpName(uri))
                .font(.inter(20, weight: .semibold, relativeTo: .title3))
                .foregroundStyle(.ink)
            TimelineView(.periodic(from: .now, by: 1)) { context in
                let code = (try? otpCode(uri: uri, unixSeconds: UInt64(max(0, context.date.timeIntervalSince1970)))) ?? first
                VStack(alignment: .leading, spacing: 8) {
                    HStack(alignment: .firstTextBaseline) {
                        Text(verbatim: OtpField.spaced(code.code))
                            .font(.mono(34, weight: .regular, relativeTo: .largeTitle))
                            .monospacedDigit()
                            .contentTransition(.numericText())
                        Spacer()
                        SystemLabel("The site will ask for it")
                    }
                    ProgressBar(fraction: Double(code.remaining) / Double(max(code.period, 1)))
                    SystemLabel(verbatim: "TOTP · \(code.code.count) · \(code.period) s")
                }
            }
            Text("Type this code on the site to finish turning 2FA on. Then save the entry.")
                .font(.inter(15))
                .foregroundStyle(.secondaryInk)
                .fixedSize(horizontal: false, vertical: true)
            Spacer()
            Button {
                add(uri)
                dismiss()
            } label: {
                Label {
                    if let destination {
                        Text("Add to \(destination)")
                    } else {
                        Text("Add to the entry")
                    }
                } icon: {
                    Icon(.Icons.check)
                }
            }
            .buttonStyle(.chjave)
            Button(QRScanner.isAvailable && !isTyping ? "Scan another code" : "Try another key") {
                found = nil
            }
            .buttonStyle(.textLink)
            .frame(maxWidth: .infinity)
        }
        .padding(20)
    }

    // MARK: Reading

    /// What the camera, a screenshot or the keyboard gave: an `otpauth://`
    /// address, or a key alone, named after the site.
    private func take(_ text: String, issuer: String = "") {
        let text = text.trimmingCharacters(in: .whitespacesAndNewlines)
        if text.lowercased().hasPrefix("otpauth-migration:") {
            failure = String(localized: "This is an export of Google Authenticator: add each code from its own QR code, on the site.")
            return
        }
        do {
            let uri = try otpAddress(text: text, issuer: issuer.trimmingCharacters(in: .whitespaces))
            _ = try otpCode(uri: uri, unixSeconds: VaultModel.now)
            failure = nil
            found = uri
        } catch {
            failure = String(localized: "This is not a 2FA setup. The QR code of a site starts with otpauth://.")
        }
    }

    /// Finds a QR code in a picture, with Vision.
    private func read(_ item: PhotosPickerItem) async {
        defer { photo = nil }
        guard let data = try? await item.loadTransferable(type: Data.self) else { return }
        var request = DetectBarcodesRequest()
        request.symbologies = [.qr]
        let payload = try? await request.perform(on: data).lazy.compactMap(\.payloadString).first
        if let payload {
            take(payload)
        } else {
            failure = String(localized: "No QR code in this picture.")
        }
    }
}
