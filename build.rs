fn main() {
    println!("cargo:rerun-if-changed=cdm/shim.cpp");
    println!("cargo:rerun-if-changed=ffi/av.h");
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
    let lib = pkg_config::Config::new().probe("libavcodec").expect("libavcodec");
    pkg_config::Config::new().probe("libavutil").expect("libavutil");
    pkg_config::Config::new().probe("libswresample").expect("libswresample");
    // libavfilter: only the `atempo` graph of `atempo.rs` (UX-SPEED).
    pkg_config::Config::new().probe("libavfilter").expect("libavfilter");
    let mut b = bindgen::Builder::default()
        .header("ffi/av.h")
        .header_contents("avfilter.h", "#include <libavfilter/avfilter.h>\n#include <libavfilter/buffersrc.h>\n#include <libavfilter/buffersink.h>\n")
        .allowlist_function("avcodec_(find_decoder|alloc_context3|open2|send_packet|receive_frame|free_context|flush_buffers)")
        .allowlist_function("av_(packet_alloc|packet_free|packet_unref|frame_alloc|frame_free|frame_unref|frame_get_buffer|malloc|mallocz|strerror|channel_layout_default|channel_layout_uninit)")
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
