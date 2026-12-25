#!/bin/sh
# omniplay 桌面安裝：執行檔、.desktop、6 個圖示（REQ-CLI-066）。
# 在解開的 tar.gz 目錄內執行：sh install.sh
# 只寫 $HOME/.local 與 $XDG_DATA_HOME 之下，不用 root，重複執行結果相同。
set -eu

here=$(cd "$(dirname "$0")" && pwd)
data=${XDG_DATA_HOME:-$HOME/.local/share}
bindir=$HOME/.local/bin
exe=$bindir/omniplay

for f in omniplay omniplay-ytbg omniplay.desktop; do
    [ -f "$here/$f" ] || { echo "install.sh: 找不到 $here/$f" >&2; exit 1; }
done
for s in 16 32 48 64 128 256; do
    [ -f "$here/icons/omniplay-$s.png" ] || { echo "install.sh: 找不到 icons/omniplay-$s.png" >&2; exit 1; }
done

mkdir -p "$bindir" "$data/applications"
cp "$here/omniplay" "$exe.new"
chmod 755 "$exe.new"
mv -f "$exe.new" "$exe"

# YouTube 輔助程式放在 omniplay 旁邊（播放器在執行檔旁找它）。
cp "$here/omniplay-ytbg" "$bindir/omniplay-ytbg.new"
chmod 755 "$bindir/omniplay-ytbg.new"
mv -f "$bindir/omniplay-ytbg.new" "$bindir/omniplay-ytbg"

# Exec 改成執行檔的絕對路徑（轉義 sed 的特殊字元）。
esc=$(printf '%s' "$exe" | sed 's/[\\&|]/\\&/g')
sed "s|^Exec=.*|Exec=$esc|" "$here/omniplay.desktop" > "$data/applications/omniplay.desktop.new"
chmod 644 "$data/applications/omniplay.desktop.new"
mv -f "$data/applications/omniplay.desktop.new" "$data/applications/omniplay.desktop"

for s in 16 32 48 64 128 256; do
    d=$data/icons/hicolor/${s}x${s}/apps
    mkdir -p "$d"
    cp "$here/icons/omniplay-$s.png" "$d/omniplay.png.new"
    chmod 644 "$d/omniplay.png.new"
    mv -f "$d/omniplay.png.new" "$d/omniplay.png"
done

# 快取工具不在時略過。
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -q -f -t "$data/icons/hicolor" >/dev/null 2>&1 || true
fi
if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database -q "$data/applications" >/dev/null 2>&1 || true
fi

echo "已安裝：$exe"
echo "已安裝：$bindir/omniplay-ytbg"
echo "已安裝：$data/applications/omniplay.desktop"
echo "已安裝：$data/icons/hicolor/<尺寸>x<尺寸>/apps/omniplay.png（6 個）"
