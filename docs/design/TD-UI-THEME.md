# TD-UI-THEME：樣式常數集中到 `src/theme.rs`

需求：REQ-STY-001（`docs/requirements/ux-style.md`）。issue #303。lead 決定 113。

本任務只搬常數，畫面不變。數值不改，顏色不換。品牌色換中性色、照網頁版改數值，由 UX-STYLE-HOME、DETAIL、PROFILE、PLAYER 做。

## 1. 模組結構

`src/theme.rs` 分成 2 部分：

1. 最上層：視窗大小（第 4 節）。
2. 每個畫面 1 個子模組。子模組內依用途分組。

| 子模組 | 引用的檔案 | 畫面 | 後續任務 |
|---|---|---|---|
| `theme::browse` | `src/browse.rs` | 選片畫面的共用部分：頁面底色、海報磚、服務段落、搜尋、狀態與錯誤框、下一集轉場、準備播放框、egui 外觀（`set_style`） | UX-STYLE-HOME |
| `theme::home` | `src/browse_home.rs`、`src/browse_nav.rs` | 首頁：頂端列、主打區、排、展開卡片、進度條 | UX-STYLE-HOME |
| `theme::detail` | `src/browse_details.rs` | 詳細頁與集清單 | UX-STYLE-DETAIL |
| `theme::profile` | `src/browse_profile.rs` | 設定檔畫面與 PIN 輸入框 | UX-STYLE-PROFILE |
| `theme::services` | `src/browse_services.rs` | 服務選單 | UX-STYLE-HOME |
| `theme::relogin` | `src/browse_relogin.rs` | 重新登入提示 | UX-STYLE-HOME |
| `theme::player` | `src/ui.rs`、`src/player_bar.rs` | 播放畫面、控制列、返回鍵、播完畫面、egui 外觀（`set_style`） | UX-STYLE-PLAYER |
| `theme::player_menu` | `src/player_menu.rs` | 音軌與字幕面板 | UX-STYLE-PLAYER |
| `theme::player_next` | `src/player_next.rs` | 選集面板、下一集提示 | UX-STYLE-PLAYER |
| `theme::test_window` | `commands/test_subs_render.rs` | 測試視窗的影片替代區 | 無 |
| `theme::subs` | `src/subs_render.rs` | 字幕陰影與底框的顏色。底框的透明度依設定在執行時算出，所以是函式 `box_bg(alpha)`（lead 同意擴大 Scope） | 無 |

每個子模組依用途分 5 組，順序固定：

| 組 | 內容 | 型別 |
|---|---|---|
| 顏色 | 底色、文字色、框線色、進度條色 | `Color32` |
| 字級 | `FontId` 與 `RichText::size` 的大小 | `f32` |
| 間距 | `add_space`、`item_spacing`、`inner_margin`、邊界、間隔 | `f32` |
| 圓角 | `rect_filled`、`rect_stroke`、`corner_radius` 的圓角 | `f32` |
| 尺寸 | 頂端列、海報磚、按鈕、面板、選單項目的寬高 | `f32` 或 `Vec2` |

## 2. 命名規則

- 名稱寫用途，不寫數值。例如 `TEXT_DIM`、`FONT_ROW_TITLE`、`RADIUS_CARD`。不用 `GRAY_160`、`F18`。
- 字級用 `FONT_` 開頭，圓角用 `RADIUS_` 開頭。
- 原本已經寫用途的常數保留原名，例如 `DIM`、`ACCENT`、`TILE_W`、`BAR_HEIGHT`。各畫面的程式不用改呼叫處。
- 同一個數值在不同畫面有不同用途時，分成不同常數。例如 `browse::DIM`、`home::DIM`、`detail::DIM` 現在都是灰 160，分屬 3 個子模組。UX-STYLE-* 改一個畫面時，不影響其他畫面。
- 同一個畫面內，同一個數值有不同用途時，也分成不同常數。例如 `browse::FONT_STATUS` 與 `browse::FONT_ERROR` 都是 20。
- 每個常數有 1 行說明，寫用在哪裡。

## 3. 各畫面引用的方式

- 畫面檔案用明確的名稱匯入：`use crate::theme::home::{ACCENT, DIM, MARGIN};`。不用 `*`。
- 原本是 `pub` 的常數，其他檔案還在用時，原檔案用 `pub use crate::theme::<子模組>::<名稱>;` 保留舊路徑。
- 由其他常數算出來的常數留在畫面檔案，例如 `browse::ROW_H`、`browse::VIEW_H`。它們只引用 theme 的常數。
- 不屬於樣式的常數留在原處：時間、捲動門檻、縮放倍數、數量、測試資料。例如 `PEEK`、`CARD_SCALE`、`DRAG_START`。
- 下列數值本任務不搬，留在原處：
  - 畫圖時的小位移，例如 `Vec2::new(8.0, 0.0)`。
  - 寫在 `Vec2`、`Rect` 算式裡的寬高與位置，例如 PIN 輸入框的 `Vec2::new(460.0, 270.0)`、頂端列項目的寬度。UX-STYLE-* 改這些數值時，順便搬到 theme。
  - 線寬，例如 `Stroke::new(1.5, ..)`。
  - 圓角 0。
  - `Color32::WHITE`、`BLACK` 等 egui 內建顏色的直接使用。
  - `src/subs_render.rs` 只搬顏色。字幕的字級、位置照 REQ-SUB 系列，留在原處。
- 新增畫面時，在 `theme.rs` 加 1 個子模組，不在畫面檔案定義顏色。

## 4. 視窗大小（lead 決定 113）

| 項目 | 內容 |
|---|---|
| 函式 | `theme::window_size() -> [f32; 2]` |
| 環境變數 | `OMNIPLAY_WINDOW_SIZE=<寬>x<高>`，邏輯像素，正整數，例如 `1248x591` |
| 沒有設定 | 1280×720（`WINDOW_SIZE_DEFAULT`） |
| 格式錯誤 | 不套用，用 1280×720。stderr 印 1 行 `[ui] window size: invalid <值>` |
| 呼叫處 | `src/browse.rs`、`src/ui.rs`（2 處）、`commands/test_video.rs`、`commands/test_subs_render.rs` |
| 第 1 格畫面 | `theme::log_window_inner(ctx)` 印 1 行 `[ui] window inner=<寬>x<高> ppp=<值>`。寬高是合成器實際給的大小，不是設定值 |

- 格式：寬與高是 1～16384 的整數，中間用 `x` 或 `X`。其他寫法都算錯誤，例如 `abc`、`1248`、`12.5x9`。
- 換數值的區間表（1280、1600）不放本任務，放 UX-STYLE-HOME（決定 113 補充第 7 點）。

## 5. 驗證

- 顏色：`rg -n 'Color32::from_' src --glob '!theme.rs'` 沒有輸出。
- 畫面不變：改前與改後的執行檔用同一份 `NFVIEW_UI_SCRIPT` 截圖。畫面包含首頁、詳細頁、設定檔畫面、播放控制列。逐像素比較，差異 0。
- 視窗大小：`1248x591`、`1888x951`、`abc` 各執行 1 次 `browse --fake`，對照 log。
