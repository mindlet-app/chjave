import ChjaveKit
import SwiftUI

extension View {
    /// Says over the screen why `work` failed, where there is no room under
    /// the button that started it.
    func failureAlert(_ title: LocalizedStringKey, _ work: Work) -> some View {
        alert(
            title,
            isPresented: Binding { work.error != nil } set: { if !$0 { work.forgetError() } },
            presenting: work.failure
        ) { _ in
            Button("OK", role: .cancel) {}
        } message: { failure in
            Text(failure)
        }
    }
}
