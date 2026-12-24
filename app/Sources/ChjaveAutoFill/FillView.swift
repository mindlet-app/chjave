import ChjaveCore
import SwiftUI

/// The screen of AutoFill: the entries of the site and the search, or one
/// entry when iOS already knows which.
struct FillView: View {
    @Bindable var model: FillModel

    var body: some View {
        NavigationStack {
            content
                .background(Color.paper)
                .navigationTitle(model.need == .password ? "Passwords" : "2FA codes")
                .navigationBarTitleDisplayMode(.inline)
                .toolbar {
                    ToolbarItem(placement: .cancellationAction) {
                        Button("Cancel") { model.answer(.nothing) }
                    }
                }
        }
        .sheet(isPresented: passphraseShown) {
            PassphraseSheet(model: model)
                .presentationDetents([.medium])
        }
        .alert(
            "Fill it all the same?",
            isPresented: Binding { model.doubt != nil } set: { if !$0 { model.doubt = nil } },
            presenting: model.doubt
        ) { doubt in
            Button("Fill") { Task { await model.choose(doubt.id, insists: true) } }
            Button("Cancel", role: .cancel) {}
        } message: { doubt in
            Text(question(about: doubt.id))
        }
    }

    @ViewBuilder
    private var content: some View {
        switch (model.stage, model.page) {
        case (.empty, _):
            Refusal(title: "No vault yet", text: "Open Chjave once: it prepares the vault for AutoFill.")
        case (_, .refused(.Insecure)):
            Refusal(title: "This page is not encrypted", text: "What is typed on it can be read on the way. Chjave fills nothing here.")
        case (_, .refused(.Malformed)):
            Refusal(title: "Unknown page", text: "The address of this page cannot be read safely. Chjave fills nothing here.")
        default:
            if let entry = model.entry {
                OneEntryView(model: model, path: entry)
            } else {
                OfferList(model: model)
            }
        }
    }

    private func question(about path: String) -> LocalizedStringKey {
        switch (model.page, model.asker) {
        case (.site, let host?):
            "Nothing says which site \(path) is for. Make sure that \(host) is the right one. With an address in the entry, Chjave checks it for you."
        case (_, let name?):
            "\(name) names no site. Make sure that \(path) is for it."
        default:
            "This app names no site. Make sure that \(path) is for it."
        }
    }

    private var passphraseShown: Binding<Bool> {
        Binding { model.isAskingPassphrase } set: { if !$0 { model.giveUpPassphrase() } }
    }
}

/// Nothing to fill, and why.
private struct Refusal: View {
    let title: LocalizedStringKey
    let text: LocalizedStringKey

    var body: some View {
        VStack(alignment: .leading, spacing: 20) {
            Mark(size: 48)
            StepTitle(title: title, text: text)
            Spacer()
        }
        .padding(20)
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

/// The entries of the site, then the whole vault for who searches.
private struct OfferList: View {
    @Bindable var model: FillModel
    @State private var isSearching = false

    var body: some View {
        List {
            if let failure = model.failure {
                Section {
                    Notice(text: failure, kind: .danger)
                        .listRowInsets(EdgeInsets())
                    if !model.isOpen {
                        Button("Enter the passphrase") { model.askPassphrase() }
                    }
                }
            }
            if model.query.isEmpty {
                site
            } else if model.isOpen {
                results
            } else {
                Section {
                    Button("Open the vault to search it") { Task { await model.open() } }
                }
            }
        }
        .listStyle(.plain)
        .scrollContentBackground(.hidden)
        .searchable(
            text: $model.query,
            isPresented: $isSearching,
            placement: .navigationBarDrawer(displayMode: .always),
            prompt: Text("Search the whole vault")
        )
        .autocorrectionDisabled()
        .textInputAutocapitalization(.never)
        // The names of every entry wait for Face ID too.
        .onChange(of: isSearching) { _, searches in
            if searches { Task { await model.open() } }
        }
    }

    private var site: some View {
        Section {
            ForEach(model.offers, id: \.entry.path) { offer in
                OfferRow(offer: offer, model: model)
            }
            if model.offers.isEmpty {
                Text("No entry is known for it. Search the vault.")
                    .font(.inter(16))
                    .foregroundStyle(.secondaryInk)
                    .listRowBackground(Color.clear)
            }
        } header: {
            if let asker = model.asker { SystemLabel(verbatim: asker) }
        }
    }

    private var results: some View {
        Section {
            ForEach(model.found, id: \.entry.path) { offer in
                OfferRow(offer: offer, model: model)
            }
            if model.found.isEmpty {
                Text("Nothing found")
                    .font(.inter(16))
                    .foregroundStyle(.secondaryInk)
                    .listRowBackground(Color.clear)
            }
        }
    }
}

/// An entry to fill, and what is known of its site when it is not this one.
private struct OfferRow: View {
    let offer: SiteOffer
    let model: FillModel

    private var entry: Entry { offer.entry }

    var body: some View {
        Button {
            Task { await model.choose(entry.path) }
        } label: {
            HStack(spacing: 12) {
                VStack(alignment: .leading, spacing: 3) {
                    Text(verbatim: entry.name)
                        .font(.inter(17, weight: .semibold))
                        .foregroundStyle(offer.fit == .elsewhere ? Color.secondaryInk : .ink)
                        .lineLimit(1)
                    if !entry.folder.isEmpty {
                        SystemLabel(verbatim: entry.folder)
                            .truncationMode(.head)
                    }
                    if offer.fit == .elsewhere, let address = offer.address {
                        Text("For \(address)")
                            .font(.inter(14))
                            .foregroundStyle(.danger)
                            .lineLimit(1)
                    }
                }
                Spacer(minLength: 8)
                if model.working == entry.path {
                    ProgressView()
                } else if entry.hasOtp == true {
                    Tag(text: "2FA")
                }
            }
            .padding(.vertical, 6)
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .disabled(model.working != nil)
        .listRowBackground(Color.clear)
    }
}

/// The suggestion tapped above the keyboard: its name, and Face ID at once.
private struct OneEntryView: View {
    let model: FillModel
    let path: String

    private var name: String { path.split(separator: "/").last.map(String.init) ?? path }
    private var folder: String { path.split(separator: "/").dropLast().joined(separator: "/") }

    var body: some View {
        VStack(spacing: 0) {
            Spacer()
            Mark(size: 48)
                .padding(.bottom, 24)
            Text(verbatim: name)
                .font(.inter(24, relativeTo: .title))
                .foregroundStyle(.ink)
                .multilineTextAlignment(.center)
            if !folder.isEmpty {
                SystemLabel(verbatim: folder)
                    .padding(.top, 6)
            }
            if let asker = model.asker {
                SystemLabel(verbatim: asker, color: .tertiaryInk)
                    .padding(.top, 2)
            }
            Spacer()
            if let failure = model.failure { Notice(text: failure, kind: .danger) }
            Spacer()
            Button {
                Task { await model.choose(path) }
            } label: {
                if model.working != nil {
                    ProgressView()
                } else if FaceID.isOn {
                    Label {
                        Text("Fill with Face ID")
                    } icon: {
                        Icon(.Icons.faceid)
                    }
                } else {
                    Text("Fill")
                }
            }
            .buttonStyle(.chjave)
            .disabled(model.working != nil)
            if FaceID.isOn, !model.isOpen {
                Button("Enter the passphrase") { model.askPassphrase() }
                    .buttonStyle(.textLink)
            }
        }
        .padding(.horizontal, 20)
        .padding(.bottom, 12)
        .frame(maxWidth: .infinity)
        .task { await model.choose(path) }
    }
}

/// The passphrase of the key, when Face ID is off or did not work.
private struct PassphraseSheet: View {
    let model: FillModel
    @State private var passphrase = ""
    @State private var isWorking = false
    @State private var failure: String?
    @FocusState private var isFocused: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            EditBox(label: "Passphrase of the key", isFocused: isFocused) {
                SecureField("Passphrase", text: $passphrase)
                    .font(.mono(16, weight: .regular, relativeTo: .body))
                    .focused($isFocused)
                    .submitLabel(.go)
                    .onSubmit { Task { await enter() } }
            }
            if let failure = failure ?? model.failure {
                Text(verbatim: failure)
                    .font(.inter(14))
                    .foregroundStyle(.danger)
            }
            Button {
                Task { await enter() }
            } label: {
                if isWorking { ProgressView() } else { Text("Unlock") }
            }
            .buttonStyle(.chjave)
            .disabled(passphrase.isEmpty || isWorking)
            Spacer()
        }
        .padding(20)
        .padding(.top, 12)
        .background(Color.paper)
        .onAppear { isFocused = true }
    }

    private func enter() async {
        guard !passphrase.isEmpty, !isWorking else { return }
        isWorking = true
        defer { isWorking = false }
        do {
            try await model.open(passphrase: passphrase)
        } catch {
            failure = describe(error)
        }
    }
}
