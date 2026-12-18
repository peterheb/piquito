import SwiftUI
import UIKit

@main
struct PiquitoApp: App {
    @UIApplicationDelegateAdaptor(AppDelegate.self) private var delegate

    /// The largest text size the app's screens follow: the third of the
    /// accessibility sizes, body text 40 against the default's 17, past the
    /// 200% Apple's Larger Text label asks for, which iOS's sizes first pass
    /// there (the second, 33, is 194%; App Store Connect, Larger Text
    /// evaluation criteria). A larger one in Settings shows as this, but in
    /// a transcript's sentences, which follow the person's choice to the
    /// largest, 53 (chosenSize; Work).
    static let largest = DynamicTypeSize.accessibility3

    var body: some Scene {
        WindowGroup {
            #if DEBUG
                if CommandLine.arguments.contains("-bench") {
                    Bench()
                } else {
                    Sized()
                }
            #else
                Sized()
            #endif
        }
    }
}

/// What iOS tells the app outside its window: a model's transfer ended
/// while the app was away (Downloader's background session), for which iOS
/// woke it, or launched it again.
final class AppDelegate: NSObject, UIApplicationDelegate {
    func application(
        _ application: UIApplication, handleEventsForBackgroundURLSession identifier: String,
        completionHandler: @escaping () -> Void
    ) {
        guard identifier == Downloader.sessionID else { return completionHandler() }
        Downloader.shared.wakeDone = completionHandler
        // the session made again, to hear what happened
        _ = Downloader.shared.session
    }
}

/// The window at the text size the person chose, up to the app's largest,
/// with that choice kept for what goes further (chosenSize).
private struct Sized: View {
    @Environment(\.dynamicTypeSize) private var chosen

    var body: some View {
        Root()
            .environment(\.chosenSize, chosen)
            .dynamicTypeSize(...PiquitoApp.largest)
    }
}

extension EnvironmentValues {
    /// The text size the person chose in Settings, past the app's largest
    /// (PiquitoApp.largest): a transcript's sentences follow it (Work).
    @Entry var chosenSize: DynamicTypeSize = .large
}
