use std::path::{Path, PathBuf};
use std::process::Command;

/// `git` in the source directory: its trimmed output, or `None` (no git, not a repository).
fn git(args: &[&str]) -> Option<String> {
    let out = Command::new("git")
        .args(args)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
        .filter(|s| !s.is_empty())
}

/// `OMNIPLAY_COMMIT` for `omniplay --version`: the first 8 characters of the built commit, else
/// `unknown` (the build never fails on it). Rebuilds when HEAD or its branch moves: the HEAD
/// file, `packed-refs` and the directory of the branch ref (a commit can create the loose ref
/// file after `git pack-refs`), only the ones that exist (a missing path would run this script
/// on every build).
fn commit() {
    let id = git(&["rev-parse", "--short=8", "HEAD"]).unwrap_or_else(|| "unknown".into());
    println!("cargo:rustc-env=OMNIPLAY_COMMIT={id}");
    let (Some(dir), Some(common)) = (
        git(&["rev-parse", "--absolute-git-dir"]),
        git(&["rev-parse", "--path-format=absolute", "--git-common-dir"]),
    ) else {
        return;
    };
    let mut watch = vec![
        Path::new(&dir).join("HEAD"),
        Path::new(&common).join("packed-refs"),
    ];
    if let Some(r) = git(&["symbolic-ref", "-q", "HEAD"]) {
        watch.extend(Path::new(&common).join(r).parent().map(Path::to_path_buf));
    }
    for p in watch.iter().filter(|p: &&PathBuf| p.exists()) {
        println!("cargo:rerun-if-changed={}", p.display());
    }
}

fn main() {
    println!("cargo:rerun-if-changed=cdm/shim.cpp");
    println!("cargo:rerun-if-changed=ffi/av.h");
    commit();
    // Windows (REQ-XPL-030): no Widevine CDM path, so no `cdm/shim.cpp`; no libav (no
    // pkg-config, no bindgen).
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        return;
    }
    cc::Build::new()
        .cpp(true)
        .std("c++17")
        .include("cdm/include")
        .file("cdm/shim.cpp")
        .compile("nfcdm");

    // libavcodec binding: only the decode API we use.
    let lib = pkg_config::Config::new()
        .probe("libavcodec")
        .expect("libavcodec");
    pkg_config::Config::new()
        .probe("libavutil")
        .expect("libavutil");
    pkg_config::Config::new()
        .probe("libswresample")
        .expect("libswresample");
    // libavfilter: only the `atempo` graph of `atempo.rs` (UX-SPEED).
    pkg_config::Config::new()
        .probe("libavfilter")
        .expect("libavfilter");
    let mut b = bindgen::Builder::default()
        .header("ffi/av.h")
        .header_contents("avfilter.h", "#include <libavfilter/avfilter.h>\n#include <libavfilter/buffersrc.h>\n#include <libavfilter/buffersink.h>\n")
        .allowlist_function("avcodec_(find_decoder|find_decoder_by_name|alloc_context3|open2|send_packet|receive_frame|free_context|flush_buffers)")
        .allowlist_function("av_(get_pix_fmt_name|packet_alloc|packet_free|packet_unref|frame_alloc|frame_free|frame_unref|frame_get_buffer|malloc|mallocz|strerror|channel_layout_default|channel_layout_uninit)")
        .allowlist_function("avfilter_(graph_alloc|graph_free|get_by_name|graph_create_filter|link|graph_config)")
        .allowlist_function("av_buffersrc_add_frame_flags|av_buffersink_get_frame")
        .allowlist_function("swr_(alloc_set_opts2|init|convert|free|get_out_samples)")
        .allowlist_type("AVSampleFormat")
        .rustified_enum("AVSampleFormat")
        .allowlist_type("AVCodecID")
        .allowlist_var("AVERROR_EOF|AV_INPUT_BUFFER_PADDING_SIZE")
        .rustified_enum("AVCodecID")
        .layout_tests(false);
    for p in &lib.include_paths {
        b = b.clang_arg(format!("-I{}", p.display()));
    }
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("av.rs");
    b.generate().expect("bindgen").write_to_file(out).unwrap();
}
