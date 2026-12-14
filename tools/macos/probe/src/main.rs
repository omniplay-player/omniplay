//! X1-macos-buildprobe: smallest Rust program that links AVFoundation.
//! It creates one AVPlayer with no item and prints its rate. It plays nothing.

#[cfg(target_os = "macos")]
fn main() {
    use objc2::MainThreadMarker;
    use objc2_av_foundation::AVPlayer;
    let mtm = MainThreadMarker::new().expect("probe: run on the main thread");
    // SAFETY: `+[AVPlayer new]` takes no arguments; the player has no item.
    let player = unsafe { AVPlayer::new(mtm) };
    let rate = unsafe { player.rate() };
    println!("probe: AVPlayer created, rate = {rate}");
}

#[cfg(not(target_os = "macos"))]
fn main() {
    eprintln!("probe: build for aarch64-apple-darwin (tools/macos/build-probe.sh)");
}
