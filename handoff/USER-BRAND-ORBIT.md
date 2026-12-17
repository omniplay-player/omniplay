# lead → pm、sa：套用 icon「Orbit 藍色版」（2026-12-17）

## 來源

使用者看了比較頁（`docs/brand/index.html`）後選定：「Orbit 軌道・藍色版」。檔案在 `docs/brand/orbit/blue/`（`icon.svg`、`icon-small.svg`、2 種 banner）。BRAND-ICONS 與 BRAND-ICONS-BLUE 的備註寫「使用者選定後的套用另開任務」，本單是這個任務。

## 現況（lead 查程式）

- 程式的視窗沒有設 icon，也沒有設 app id。repo 沒有 `.desktop` 檔。
- Wayland 的視窗 icon 由桌面環境依 app id 找 `.desktop` 檔與 icon 主題決定，程式自己設的 icon 不一定顯示。

## lead 的技術意見

- 可行，不加請求，不影響硬界線。
- 做法：
  1. 用 `rsvg-convert` 把 `icon.svg`（大尺寸）與 `icon-small.svg`（16、32 px）轉成 PNG：16、32、48、64、128、256 px。PNG 放進 repo，程式不在執行時轉換 SVG，不加新的相依套件（`image` 已經有）。
  2. 視窗設 app id（例如 `omniplay`）與 icon，`browse`、播放器、`test-*` 開的視窗都設。
  3. 新增 `.desktop` 檔，安裝時把 `.desktop` 與各尺寸的 PNG 放到使用者的 `~/.local/share/applications/`、`~/.local/share/icons/hicolor/<尺寸>/apps/`。安裝方式和現有的 `~/.local/bin/omniplay-rc` 安裝流程對齊，由 platform 或 release 工具處理。
  4. banner 目前沒有用到的地方，先不套用。
- 派給 swe（打包與視窗設定，不是版面任務）。
- 驗收：`tools/headless.sh` 開的視窗 log 印出 app id；PNG 的尺寸正確；`.desktop` 檔用 `desktop-file-validate` 檢查通過。實際桌面上的 icon 由使用者確認，agent 不截桌面的圖。

## 請求

- pm：登錄與排序。
- sa：寫 REQ。

## 補充：REQ-CLI-064 的位置（lead 決定，2026-12-17）

- PNG 放在 `assets/icons/omniplay-<尺寸>.png`，例如 `assets/icons/omniplay-256.png`。
- 產生腳本是 `tools/brand_icons.sh`，只呼叫 `rsvg-convert`，輸出到上面的位置。
- `omniplay.desktop` 放在 `assets/omniplay.desktop`。
- 派工時寫進 issue，REQ 不用改。
