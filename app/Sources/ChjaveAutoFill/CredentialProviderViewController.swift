import AuthenticationServices
import SwiftUI

/// The way in for iOS: it asks for a password or a 2FA code for a site, and
/// gets the one the person chose. Nothing is given without them.
final class CredentialProviderViewController: ASCredentialProviderViewController {
    private var model: FillModel?

    // MARK: What iOS asks

    override func prepareCredentialList(for serviceIdentifiers: [ASCredentialServiceIdentifier]) {
        show(FillModel(.password, for: serviceIdentifiers))
    }

    override func prepareOneTimeCodeCredentialList(for serviceIdentifiers: [ASCredentialServiceIdentifier]) {
        show(FillModel(.code, for: serviceIdentifiers))
    }

    /// A suggestion above the keyboard was tapped. Face ID comes first,
    /// always: iOS then asks for the screen below.
    override func provideCredentialWithoutUserInteraction(for credentialRequest: any ASCredentialRequest) {
        extensionContext.cancelRequest(withError: ASExtensionError(.userInteractionRequired))
    }

    override func prepareInterfaceToProvideCredential(for credentialRequest: any ASCredentialRequest) {
        let identity = credentialRequest.credentialIdentity
        show(FillModel(
            credentialRequest.type == .oneTimeCode ? .code : .password,
            for: [identity.serviceIdentifier],
            entry: identity.recordIdentifier
        ))
    }

    // MARK: What it gets

    private func show(_ model: FillModel) {
        self.model = model
        model.answer = { [weak self] in self?.finish($0) }
        let host = UIHostingController(rootView: FillView(model: model).tint(.highlight))
        addChild(host)
        host.view.frame = view.bounds
        host.view.autoresizingMask = [.flexibleWidth, .flexibleHeight]
        view.addSubview(host.view)
        host.didMove(toParent: self)
    }

    private func finish(_ answer: FillModel.Answer) {
        model?.close()
        switch answer {
        case .password(let user, let password):
            extensionContext.completeRequest(withSelectedCredential: ASPasswordCredential(user: user, password: password))
        case .code(let code):
            extensionContext.completeOneTimeCodeRequest(using: ASOneTimeCodeCredential(code: code))
        case .nothing:
            extensionContext.cancelRequest(withError: ASExtensionError(.userCanceled))
        }
    }

    /// iOS may keep this process for the next request: the keys do not wait
    /// there, opened.
    override func viewDidDisappear(_ animated: Bool) {
        super.viewDidDisappear(animated)
        model?.close()
    }
}
