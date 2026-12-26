# UX-EXPIRED-ROW-TOP 驗收（issue #1067，PR #1080）

- 版本：main `e24b7375`，release 建置。
- 執行方式：`tools/headless.sh` 加 `browse --fake tests/fixtures/browse`。每次用暫時的 HOME、XDG_CONFIG_HOME、XDG_DATA_HOME、XDG_CACHE_HOME。
- 視窗 1280×720，`NFVIEW_UI_LAYOUT=1`，操作用 `NFVIEW_UI_SCRIPT`。下面的座標是 log 的邏輯像素。
- 6 次執行的結束碼都是 0。
- 截圖只用來看畫面，不放進 repo。

## 結果

| 項 | 結果 | 判定 |
|---|---|---|
| 1. (k) | 見第 1 節 | PASS |
| 2. (l) | 見第 2 節 | PASS |
| 3. (m) | 見第 3 節 | PASS |
| 4. (n) | 見第 4 節 | PASS |
| 5. 鍵盤焦點 | 見第 5 節 | PASS |
| 6. grid 分區 | 見第 6 節 | 沒有 `Tabs` 行 |

## 1. (k)：只有 Disney+ 失效

設 `NFVIEW_FAKE_AUTH_EXPIRED=disney`。選設定檔後，log 有下面 3 行：

- `layout expired bars=disney@48,416,1184,44`
- `layout home … rows=0@502,1@700`
- `billboard service=netflix`

主打區的下緣是 400。失效列在 416 到 460 之間。第 1 排「繼續觀看」的卡片從 502 開始。

不捲動的截圖中，失效列在主打區之下、「繼續觀看」之上。列的文字是「Disney+ 登入已失效。背景更新失敗。」，有「重新登入」與「稍後」2 個按鈕。列的底色是灰（`bg=303030ff`），框線也是灰（`edge=606060ff`），沒有品牌配色。

## 2. (l)：2 個服務都失效

設 `NFVIEW_FAKE_AUTH_EXPIRED=netflix,disney`，分 2 種情況執行。

| 情況 | log | 畫面 |
|---|---|---|
| 沒有快取 | `bars=netflix@48,96,…;disney@48,148,…` | 2 列在頁面頂端下方，Netflix 在前。沒有片子列 |
| 有快取（同一個 HOME 先正常執行 1 次） | 同上，加上 `rows=0@234,1@432,2@630` | 2 列在第 1 排之上，Netflix 在前 |

- 2 種情況都沒有主打區。所以「主打區之下」只能確認到「頁面頂端下方」。這和設計文件第 2 節相符：沒有主打區時，第 1 列在頁面頂端下方 12 px。
- 有快取的情況，log 是 `section=netflix expired … rows=11 cache=fetched=…` 與 `section=disney expired … rows=0 cache=none`。Disney+ 沒有寫出快取，所以只有 Netflix 的片子列。
- 頁面往下捲時，Netflix 的列離開畫面。log 的 `bars=` 只列出畫面內的列，所以只剩 `disney`。捲回頂端後，2 列都回來了。

## 3. (m)：啟動後才失效

設 `--fake-fail disney.play:0:600`，啟動時登入有效。操作順序：

1. 選設定檔。
2. 在 Disney+ 的卡片「HERO B」按 `Enter`，開詳細頁。
3. 再按 `Enter`，開始播放。

log：

- `play service=disney id=entity-…0002`
- `play error … not logged in`
- `login expired service=disney part=play`
- `relogin open service=disney … from=Home`
- `layout expired bars=disney@48,416,1184,44`

在重新登入畫面按 `Esc`，再按 1 次 `Esc` 回到首頁。截圖中失效列在主打區之下、第 1 排之上。位置和 (k) 相同。

## 4. (n)：拆開模式

在設定檔寫 `view_mode` 是 `split`。log 有 `view mode=split source=settings`。

- 首頁上方是 Netflix 分區（分區標題、設定檔按鈕、片子列）。主打區之下沒有失效列。
- 捲到頁尾，「Disney+」分區標題的下面是失效列，在分區的最上方。這和以前的位置相同。

## 5. 鍵盤焦點

這次執行的條件和 (k) 相同。選設定檔後，焦點在第 1 排的第 1 張卡片（`focus row=0 col=0`）。

| 時間 | 按鍵 | log |
|---|---|---|
| t=7 | `↑` | `focus bar-relogin=disney` |
| t=9 | `↑` | `focus billboard=play` |
| t=11 | `↓` | `focus bar-relogin=disney` |
| t=13 | `↓` | `focus bar-relogin=disney off`（回到第 1 排） |
| t=14 | `↑` | `focus bar-relogin=disney` |
| t=15 | `Enter` | `relogin open service=disney id=- from=Home` |

從主打區往下、從第 1 排往上，都到「重新登入」按鈕。按 `Enter` 開啟重新登入畫面。

## 6. grid 分區（PR #1080 審查備註）

(k) 與 (l) 的 3 次執行都有 `NFVIEW_UI_LAYOUT=1`。log 都沒有 `layout grid tabs` 這一行，畫面也沒有分頁列。所以第 1、2 點的首頁沒有 grid 分區，沒有 `Tabs` 行，也就沒有截圖要附。(m)、(n) 也沒有這一行。
