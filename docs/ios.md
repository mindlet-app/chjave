# iPhone: the APIs behind the roadmap

What each step of the iPhone section of [ROADMAP.md](../ROADMAP.md) rests on: the API,
the first iOS that has it, the source. Gathered on 8 December 2026, Xcode 27.2.
"To verify" marks what the documentation does not settle: check it on a device before
building on it.

Apple's documentation is read through the `sosumi` MCP server of this project
(`.mcp.json`); `AS` below is
`https://developer.apple.com/documentation/authenticationservices`.

## Core: OpenPGP and Git in-process

| Need | Choice | Why |
| --- | --- | --- |
| OpenPGP | `pgp` 0.22 (rPGP), `rpgpie` 0.13 for the choice of subkeys | Pure Rust, nothing in C to build for iOS. RFC 9580 and v4 keys, cv25519, P-256, RSA. Decrypts the OCB packets GnuPG 2.3+ writes to keys that advertise AEAD; Sequoia 2.x removed them. MIT/Apache-2.0. Audited (Radically Open Security, 2024) |
| Hardware key | `openpgp-card` 0.7, `openpgp-card-rpgp` 0.10 | Transport-agnostic: Swift carries the APDUs over CoreNFC (`NFCISO7816Tag`, AID `D27600012401`) or CryptoTokenKit for USB-C. About 100 lines of Swift. Pass for iOS does the same with YubiKit |
| Git | `git2` 0.21 (libgit2 1.9, `vendored-openssl`) | gitoxide (`gix` 0.91) does not push and needs an `ssh` binary. Pass for iOS ships libgit2 too. Wait for libgit2 2.0 final before moving |
| SSH | `git2` with libssh2, or a transport on `russh` | Key ed25519 made on the iPhone, kept in the keychain |
| Bridge | UniFFI 0.33, one `chjave-ffi` | `aarch64-apple-darwin`, `aarch64-apple-ios`, `aarch64-apple-ios-sim` in one XCFramework. Kotlin bindings for Android from the same crate |

To verify: that GnuPG 2.5 post-quantum keys (`ky768_cv25519`, v5) are refused by name,
not silently; that the whole core builds for `aarch64-apple-ios`; that a Secure Enclave
P-256 key works as a `.gpg-id` recipient end to end (ECDH in the Enclave, KDF and key
unwrap in Rust).

Sources: https://github.com/rpgp/rpgp/blob/main/docs/IMPL_STATUS.md ·
https://gitlab.com/sequoia-pgp/sequoia/-/blob/main/openpgp/NEWS ·
https://github.com/GitoxideLabs/gitoxide/blob/main/crate-status.md ·
https://github.com/mozilla/uniffi-rs/blob/main/CHANGELOG.md ·
https://gitlab.com/timvisee/prs (the closest model: rPGP and cards, LGPL) ·
ripasso is GPL-3.0-only: read it, do not copy it.

## AutoFill (`AuthenticationServices`)

The extension subclasses `ASCredentialProviderViewController`; app and extension carry
`com.apple.developer.authentication-services.autofill-credential-provider`. What it
offers is declared in `Info.plist`, `NSExtensionAttributes ›
ASCredentialProviderExtensionCapabilities`.

| Feature | API | iOS |
| --- | --- | --- |
| Suggestions above the keyboard | `ASCredentialIdentityStore.shared.saveCredentialIdentities(_:)`, `ASPasswordCredentialIdentity` (`rank`). Identities only, never secrets. Emptied when the extension is turned off | 12, generic form 17 |
| Fill without UI / ask for Face ID | `provideCredentialWithoutUserInteraction(for:)`; locked → `ASExtensionError.userInteractionRequired`, then `prepareInterfaceToProvideCredential(for:)` | 17 |
| Full list | `prepareCredentialList(for:requestParameters:)` | 17 |
| Apps as well as sites | `ASCredentialServiceIdentifier` `.app`, `displayName` | 26.2 |
| 2FA codes | `ProvidesOneTimeCodes`, `ASOneTimeCodeCredentialIdentity`, `prepareOneTimeCodeCredentialList(for:)`, `completeOneTimeCodeRequest(using:)` | 18 |
| Any text field | `ProvidesTextToInsert`, `prepareInterfaceForUserChoosingTextToInsert()`, `completeRequest(withTextToInsert:)` | 18 |
| Save a new password | `SupportsSavePasswordCredentials`, `performWithoutUserInteractionIfPossible(savePasswordRequest:)`, `prepareInterface(for: ASSavePasswordRequest)`, `completeSavePasswordRequest`. `event`: `.formDidDisappear`, `.generatedPasswordFilled`, `.userInitiated` | 26.2 |
| Generate on a sign-up form | `SupportsGeneratePasswordCredentials`, `performWithoutUserInteraction(generatePasswordsRequest:)`, `ASGeneratePasswordsRequest` (`passwordFieldPasswordRules`, `passwordRulesFromQuirks`), `ASGeneratedPassword(kind:value:)` with `.strong`, `.alphanumeric`, `.passphrase` | 26.2 |
| Codes received by SMS or email | `ASDeliveredVerificationCodesManager.oneTimeCodes(preferredDuration:anchor:)`, `consumeOneTimeCode(_:)`. Only for an enabled provider, with consent | 27 |
| Turn Chjave on from the app | `ASSettingsHelper.requestToTurnOnCredentialProviderExtension()` (once per 10 s), `openCredentialProviderAppSettings()` | 18 / 17 |

Shipped by others on 26.2: RoboForm (save and generate in Safari and apps), 1Password
8.12.10 (generate and save, asking first).

### What the app and the extension share

`ChjaveAutoFill` (`app.mindlet.chjave.autofill`) opens the same store as the app. It never
syncs, and keeps nothing: the keys are forgotten as soon as it answered.

| What | Where |
| --- | --- |
| The store, the usage notes | App Group `group.app.mindlet.chjave`, `Library/Application Support/Chjave` |
| The private key, its passphrase behind Face ID | Keychain, same group used as access group |
| Whether Face ID is on | `UserDefaults` of the group |
| SSH keys, tokens, the public keys checked | Keychain of the app alone |

A store from before AutoFill is copied to the group, compared file by file, then given its
final name; the old copy goes once the vault opened from the new place. A build signed
without the group keeps everything where it was, and shows no AutoFill settings.

iOS is told the name of an entry, its site, and whether it has a code, after each sync.
The username is not there: only the decrypted entry has it.

### To do once on the Apple account

The simulator needs none of this. A build for a real iPhone does, with an account of the
team `H852PCKRZ7` that may edit identifiers (Account Holder or Admin), on
https://developer.apple.com/account/resources/identifiers:

1. **Identifiers › + › App Groups**: description `Chjave`, identifier
   `group.app.mindlet.chjave`.
2. **Identifiers › App IDs › `app.mindlet.chjave`** (create it if it is not there, explicit,
   not a wildcard): turn on **App Groups**, *Configure*, choose `group.app.mindlet.chjave`;
   turn on **AutoFill Credential Provider**; save.
3. **Identifiers › + › App IDs › App**: description `Chjave AutoFill`, explicit bundle ID
   `app.mindlet.chjave.autofill`; the same two capabilities, the same group.
4. Changing capabilities makes the existing profiles invalid. With automatic signing, Xcode
   makes new ones: *Settings › Accounts*, sign in, then build the scheme `ChjaveMobile`
   on the iPhone. Xcode can also do steps 1 to 3 itself, from *Signing & Capabilities* of
   both targets, but the project is generated: the entitlements files in the repository
   are what counts.
5. For TestFlight or the App Store with manual profiles: one *App Store Connect* profile for
   each of the two App IDs.
6. On the iPhone: *Settings › General › AutoFill & Passwords*, turn Chjave on. The
   settings of Chjave lead there.

### Seen in the simulator (iOS 27.2)

- The identity store does not work there: its service (`CredentialProviderExtensionHelper`)
  never starts, so there are no suggestions above the keyboard, and
  `ASCredentialIdentityStore.state()` always says off. The list, behind *Passwords*
  above the keyboard, works.
- Safari names the whole address of the page (`.URL`), and offers no password at all
  on a page without encryption, `localhost` aside.
- `requestToTurnOnCredentialProviderExtension()` may answer no without asking anything:
  the button then leads to the settings.
- Memory: 35 MB at most, list, Face ID and decryption included, in a debug build with a small
  store and an RSA 3072 key.

To verify on an iPhone: the suggestions above the keyboard, for passwords and for codes; how
iOS matches a `.domain` identity with subdomains, since it alone knows the page then; the
memory with a large store.

To verify: the exact label iOS shows for a generated password from Chjave ("Use Strong
Password" or the kind's `localizedName`); the memory limit of the extension (about
120 MB per KeePassium and Bitwarden, no Apple figure); whether macOS (AppKit, not
Catalyst) has the save and generate requests: the documentation lists Mac Catalyst 26.2
only.

Sources: AS/ascredentialproviderviewcontroller · AS/ascredentialidentitystore ·
AS/assavepasswordrequest · AS/asgeneratepasswordsrequest · AS/assettingshelper ·
AS/asdeliveredverificationcodesmanager ·
https://developer.apple.com/documentation/authenticationservices/providing-one-time-passcodes-to-autofill ·
https://developer.apple.com/videos/play/wwdc2024/10125/ ·
https://blog.roboform.com/2026/01/16/roboform-now-autosaves-and-generates-passwords-in-safari-ios-apps/

## Passkeys

| Feature | API | iOS |
| --- | --- | --- |
| Sign in | `ASPasskeyCredentialIdentity`, `ASPasskeyCredentialRequest`, `ASPasskeyAssertionCredential(userHandle:relyingParty:signature:clientDataHash:authenticatorData:credentialID:)` | 17 |
| Create | `ProvidesPasskeys`, `prepareInterface(forPasskeyRegistration:)`, `ASPasskeyRegistrationCredential(relyingParty:clientDataHash:credentialID:attestationObject:)`; `excludedCredentials` (18), `supportedAlgorithms` | 17 |
| Automatic upgrade after a password sign-in | `SupportsConditionalPasskeyRegistration`, `performWithoutUserInteractionIfPossible(passkeyRegistration:)`. No UI; Apple's conditions: vault unlocked, the account's password filled recently, no passkey yet; the password is kept | 18 |
| PRF, largeBlob | `ASPasskeyCredentialExtensionInput`, `ASPasskeyAssertionCredentialExtensionOutput`, `ASPasskeyRegistrationCredentialExtensionOutput` | 18 |
| Signals from the sites | `reportUnknownPublicKeyCredential(forRelyingParty:credentialID:)`, `reportAllAcceptedPublicKeyCredentials(…)`, `reportPublicKeyCredentialUpdate(…)`, `reportUnusedPasswordCredential(forDomain:userName:)` | 26 (to verify) |
| Credential exchange (FIDO CXP) | `ASCredentialImportManager.importCredentials(token:)`, `ASCredentialExportManager`; `SupportsCredentialExchange`, `SupportedCredentialExchangeVersions = ["1.0"]`, `NSUserActivityTypes` with `ASCredentialExchangeActivityType`. PRF and largeBlob in the exchange: 26.4 | 26 |

What Chjave does itself, from WebAuthn (Apple does not spell it out): a P-256 key
(COSE −7) made with CryptoKit, a random credential ID, the authenticator data (hash of
the site, UP/UV/BE/BS/AT flags, counter 0 as synced passkeys do, AAGUID, public key in
COSE), a "none" attestation in CBOR, the signature of `authenticatorData ||
clientDataHash`. The private key, user handle, site and username go in the entry,
encrypted like the rest. To verify: what makes an app appear in the export list of the
Passwords app (one report of a provider that never shows).

Sources: AS/aspasskeyregistrationcredential · AS/aspasskeycredentialrequest ·
AS/ascredentialimportmanager · AS/ascredentialexportmanager ·
https://developer.apple.com/videos/play/wwdc2025/279/

## The rest of the system

| Need | API | iOS | Note |
| --- | --- | --- | --- |
| Clipboard of this iPhone, emptied by iOS | `UIPasteboard.general.setItems(_:options:)` with `.localOnly`, `.expirationDate` | 10 | The main mechanism: an app cannot write the clipboard from the background reliably. `concealed:` variants appear in 27.3, behaviour to verify. `changeCount` returns to 0 at restart since 27 |
| Countdown in the Dynamic Island | ActivityKit `Activity.request`, `Text(timerInterval:pauseTime:countsDown:showsHours:)`, `Button(intent:)` with a `LiveActivityIntent` | 16.1 / 17 | 4 KB of state, 8 h at most. Clearing the clipboard from that intent in the background: to verify, `expirationDate` stays the fallback |
| Controls | `ControlWidgetButton`, `ControlWidgetToggle`, `AppIntentControlConfiguration` | 18 | Control Center, Lock Screen, Action button |
| Widgets | WidgetKit, `privacySensitive()` | 17 | Nothing secret |
| Shortcuts, Siri | App Intents, `IntentAuthenticationPolicy.requiresLocalDeviceAuthentication`; `LongRunningIntent` (27); `@AppIntent(.tool)` in the Siri preview of December 2026 | 16+ | Intents that copy return no value |
| Spotlight | `IndexedEntity`, `@Property(indexingKey:)` | 26 | Names only, opt-in |
| Keychain | `kSecAttrAccessibleWhenUnlockedThisDeviceOnly`, `SecAccessControl(.biometryCurrentSet)`, a shared access group | — | |
| Secure Enclave | CryptoKit `SecureEnclave.P256.KeyAgreement`; `MLKEM768/1024` | 13 / 26 | |
| Files of the store | `NSFileProtectionCompleteUntilFirstUserAuthentication` | — | The `.gpg` files are already encrypted; `Complete` would stop a sync while locked |
| App switcher, screen capture | a cover when `scenePhase != .active`; `UITraitCollection.sceneCaptureState` | 17 | `UIScreen.isCaptured` deprecated in 27 |
| Sync after leaving | `BGContinuedProcessingTask` (started by a tap, system progress), `BGAppRefreshTask` | 26 / 13 | Reports of failures in production: keep the sync on opening |
| QR code | VisionKit `DataScannerViewController` (camera), Vision `DetectBarcodesRequest` (photo, screenshot) | 16 / 18 | |
| A store in Files | `fileImporter` for a folder, security-scoped bookmark | 13 | |
| Design | Liquid Glass: `glassEffect`, `GlassEffectContainer`, `Tab(role: .search)`, `tabBarMinimizeBehavior` (26); `toolbarMinimizationBehavior`, `TabRole.prominent`, `reorderable()` (27) | 26 / 27 | |
| On-device assistant | Foundation Models | 26 | Second provider of the assistant, nothing leaves the iPhone |

Sources: https://developer.apple.com/documentation/uikit/uipasteboard ·
https://developer.apple.com/documentation/activitykit/displaying-live-data-with-live-activities ·
https://developer.apple.com/documentation/widgetkit/creating-controls-to-perform-actions-across-the-system ·
https://developer.apple.com/documentation/updates/appintents ·
https://developer.apple.com/documentation/backgroundtasks/performing-long-running-tasks-on-ios-and-ipados ·
https://developer.apple.com/documentation/visionkit/datascannerviewcontroller ·
https://developer.apple.com/documentation/updates/swiftui ·
https://developer.apple.com/forums/thread/100501 (no clipboard in the background)

## Tools for Claude in this project

Declared in `.claude/settings.json` and `.mcp.json`, so every session here has them:

- `swiftui-pro` (Paul Hudson): the mistakes models make in SwiftUI
- `swift-concurrency` (Antoine van der Lee): Swift 6, actors, `Sendable`
- `sosumi`: Apple's documentation, the Human Interface Guidelines, WWDC transcripts

Already installed for the user: `swift-lsp` (Anthropic, SourceKit-LSP).

To install by hand, because Claude Code asks to confirm the command Xcode runs:
Apple's Xcode plugin, which gives Claude the build, tests, previews, simulator and the
documentation search of Xcode 27, plus Xcode's own skills (SwiftUI, App Intents,
what's new in 27…). In Xcode › Settings › Intelligence, allow external agents, then:

```bash
claude plugin install xcode@claude-plugins-official
```
