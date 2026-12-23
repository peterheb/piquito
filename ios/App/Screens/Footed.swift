import SwiftUI

/// A page that scrolls over its action, which stays in sight at the bottom,
/// as Android's Footed: under a list of six models, Download was past a
/// phone's lower edge (1.2.0). With more of the page under it, a hairline of
/// sunk is over it. Where it would take more than a third of the height, on
/// a phone on its side or at a large text size, it ends the page and scrolls
/// with it.
struct Footed<Content: View, Foot: View>: View {
    @ViewBuilder let content: Content
    @ViewBuilder let foot: Foot
    @State private var tall: CGFloat = 0
    @State private var more = false

    var body: some View {
        GeometryReader { g in
            let keep = tall * 3 <= g.size.height
            ScrollView {
                VStack(spacing: 0) {
                    content
                    if !keep { measured }
                }
            }
            .scrollBounceBehavior(.basedOnSize)
            .onScrollGeometryChange(for: Bool.self) { s in
                // the container is what its insets leave of the scroll view, and
                // the offset at its start the top one's less than 0
                s.contentOffset.y + s.contentInsets.top + s.containerSize.height
                    < s.contentSize.height - 1
            } action: { _, now in
                more = now
            }
            .safeAreaInset(edge: .bottom, spacing: 0) {
                if keep {
                    measured
                        .background(Pk.ground)
                        .overlay(alignment: .top) {
                            if more { Pk.sunk.frame(height: 1) }
                        }
                }
            }
        }
    }

    private var measured: some View {
        VStack(alignment: .leading, spacing: 0) { foot }
            .frame(maxWidth: .infinity)
            .onGeometryChange(for: CGFloat.self) {
                $0.size.height
            } action: {
                tall = $0
            }
    }
}
