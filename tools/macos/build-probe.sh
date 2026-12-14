#!/usr/bin/env bash
# X1-macos-buildprobe: cross build the macOS probe on Linux, make Probe.app, ad-hoc sign it.
# Needs: rustup target aarch64-apple-darwin, the xtool Darwin SDK, rcodesign (cargo install apple-codesign).
# It does not run the program (Linux cannot run Mach-O).
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
bundle="${XTOOL_SDK_BUNDLE:-$HOME/.swiftpm/swift-sdks/darwin.artifactbundle}"
sdk="$bundle/Developer/Platforms/MacOSX.platform/Developer/SDKs/MacOSX.sdk"
toolset="$bundle/toolset/bin"
# LD64 overrides the linker, e.g. LD64=/usr/bin/ld64.lld (LLD 23 prints no platform warning).
ld64="${LD64:-$toolset/ld64.lld}"
target=aarch64-apple-darwin
out="$here/out"
app="$out/Probe.app"

[ -d "$sdk" ] || { echo "build-probe: no MacOSX.sdk at $sdk (run xtool sdk install)" >&2; exit 1; }
[ -x "$ld64" ] || { echo "build-probe: no linker at $ld64" >&2; exit 1; }
command -v rcodesign >/dev/null || { echo "build-probe: no rcodesign (cargo install apple-codesign --locked)" >&2; exit 1; }
rustup target list --installed | grep -qx "$target" || { echo "build-probe: rustup target add $target" >&2; exit 1; }

# Linker: ld64.lld (default: the SDK's). rustc reads SDKROOT and passes -syslibroot.
# The linker flavor is ld64.lld so that rustc passes ld64 arguments, not cc arguments.
echo "build-probe: linker $ld64 ($("$ld64" --version))"
(
  cd "$here/probe"
  SDKROOT="$sdk" CARGO_TARGET_AARCH64_APPLE_DARWIN_LINKER="$ld64" \
    CARGO_TARGET_AARCH64_APPLE_DARWIN_RUSTFLAGS="-C linker-flavor=ld64.lld" \
    cargo build --release --target "$target"
)
bin="$here/probe/target/$target/release/probe"

rm -rf "$app"
mkdir -p "$app/Contents/MacOS"
cp "$bin" "$app/Contents/MacOS/probe"
cat > "$app/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleDevelopmentRegion</key><string>en</string>
	<key>CFBundleExecutable</key><string>probe</string>
	<key>CFBundleIdentifier</key><string>dev.omniplay.probe</string>
	<key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
	<key>CFBundleName</key><string>Probe</string>
	<key>CFBundlePackageType</key><string>APPL</string>
	<key>CFBundleShortVersionString</key><string>0.1.0</string>
	<key>CFBundleSupportedPlatforms</key><array><string>MacOSX</string></array>
	<key>CFBundleVersion</key><string>1</string>
	<key>LSMinimumSystemVersion</key><string>11.0</string>
</dict>
</plist>
PLIST
printf 'APPL????' > "$app/Contents/PkgInfo"

# Ad-hoc signature: no certificate, no Apple account.
rcodesign sign "$app"

echo "== file"
file "$app/Contents/MacOS/probe"
echo "== dylibs"
llvm-objdump --macho --dylibs-used "$app/Contents/MacOS/probe"
echo "== AVPlayer class binding"
llvm-objdump --macho --bind "$app/Contents/MacOS/probe" | grep 'OBJC_CLASS_\$_AVPlayer'
echo "== rcodesign verify (Mach-O)"
# rcodesign 0.29.0 verify takes only a Mach-O file, not a bundle (src/cli/mod.rs:1799).
# An ad-hoc signature has an empty CMS blob. verify parses it and always reports
# "CMS error: missing further values" (src/verify.rs:273). Accept only that line.
# A code digest mismatch or any other problem fails the build.
problems="$(rcodesign verify "$app/Contents/MacOS/probe" 2>&1 || true)"
echo "$problems"
unexpected="$(echo "$problems" | grep -v -e '^(the verify command is known to be buggy' \
  -e '^CMS error: missing further values (at position 0)$' \
  -e '^Error: problems reported during verification$' || true)"
[ -z "$unexpected" ] || { echo "build-probe: verify FAILED" >&2; exit 1; }
echo "== bundle seal (Info.plist and CodeResources digests)"
info="$(rcodesign print-signature-info "$app")"
for f in Info.plist _CodeSignature/CodeResources; do
  sum="$(sha256sum "$app/Contents/$f" | cut -d' ' -f1)"
  echo "$info" | grep -q -e "'Info (1): $sum'" -e "'Resources (3): $sum'" \
    || { echo "build-probe: $f digest $sum not in the code directory" >&2; exit 1; }
  echo "ok $f $sum"
done
echo "build-probe: done: $app"
