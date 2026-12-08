import SwiftUI

/// What the app switcher shows of Chjave: the sign, nothing of the vault.
struct PrivacyCover: View {
    var body: some View {
        Color.paper
            .ignoresSafeArea()
            .overlay {
                Mark(size: 56)
            }
            .accessibilityHidden(true)
    }
}
