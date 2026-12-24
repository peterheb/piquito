import AVFoundation
import PiquitoCore

/// About's bird heard, when it is tapped: a second and a half of tune, as
/// long as the bubble it draws (the core's chirp.rs, whose sound this is).
/// Another tap starts it again, as it does the bubble.
@MainActor
final class Chirp {
    static let shared = Chirp()
    private var player: AVAudioPlayer?

    /// The sound made ready, off the main thread, as About opens, so that
    /// the first tap is answered at once.
    func prepare() {
        guard player == nil else { return }
        Task.detached(priority: .utility) {
            var n = 0
            guard let bytes = pkapp_chirp(&n) else { return }
            let wav = Data(bytes: bytes, count: n)
            await MainActor.run {
                if self.player == nil { self.player = try? AVAudioPlayer(data: wav) }
            }
        }
    }

    func sing() {
        guard let player else { return }
        // Silent while the iPhone is, and over other apps' music without
        // stopping it: not a recording someone asked to hear. While one
        // plays, its session stays as it is.
        if !Player.shared.playing && Clips.shared.playing == nil {
            try? AVAudioSession.sharedInstance().setCategory(.ambient)
        }
        player.currentTime = 0
        let played = player.play()
        trace(
            "about: the bird sings: \(played), \(AVAudioSession.sharedInstance().category.rawValue)"
        )
    }

    /// About has closed.
    func hush() {
        player?.stop()
    }
}
