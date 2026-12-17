fn main() {
    println!("cargo:rerun-if-changed=cdm/shim.cpp");
    println!("cargo:rerun-if-changed=ffi/av.h");
    cc::Build::new()
        .cpp(true)
        .std("c++17")
        .include("cdm/include")
        .file("cdm/shim.cpp")
        .compile("nfcdm");

    // Windows: build only (PUB-REPO). No libav (no pkg-config, no bindgen).
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        return;
    }

    // libavcodec binding: only the decode API we use.
    let lib = pkg_config::Config::new().probe("libavcodec").expect("libavcodec");
    pkg_config::Config::new().probe("libavutil").expect("libavutil");
    pkg_config::Config::new().probe("libswresample").expect("libswresample");
    let mut b = bindgen::Builder::default()
        .header("ffi/av.h")
        .allowlist_function("avcodec_(find_decoder|alloc_context3|open2|send_packet|receive_frame|free_context|flush_buffers)")
        .allowlist_function("av_(packet_alloc|packet_free|packet_unref|frame_alloc|frame_free|frame_unref|malloc|mallocz|strerror|channel_layout_default|channel_layout_uninit)")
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
