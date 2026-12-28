# qa：DEF-YT-WATCH-CHANNEL（#1195，PR #1196）

- 日期：2026-12-29
- 版本：main c3bc75be 的 release build（用 `git archive` 取出後建置）。改版前的比較用 eeb9cd5c 的 release build。
- qa-p 沒有起（API 額度不足），所以由 qa 實測。不用租約。

## 結論

| 項目 | 結果 |
|---|---|
| 驗收 3：`browse --fake` 開一般卡片的觀看頁，頻道列和改版前相同 | 通過 |
| 驗收 4：首頁按 Shorts 卡片，展開卡按「展開」，觀看頁有頻道名稱，按名稱開到頻道頁 | 通過（用已登入的帳號，見第 2 節） |

## 1. 驗收 3

- 用 `tools/headless.sh` 跑 `browse --fake`，用暫時的 HOME 與 XDG 目錄，設 `NFVIEW_UI_LAYOUT=1`。視窗 1280x720。
- fixture 用 `docs/qa/Y-SHORTS-SHELF.md` 的複本（加了 `shorts`）。
- 操作：點 YouTube，選第 1 列第 2 張（`vid-002`），按 `Enter`。在展開卡按「展開」（`tap=523,586`）。`youtube watch open via=expand` 之後存畫面。
- 2 個版本用同一份腳本。

| 比較 | 結果 |
|---|---|
| 頻道列的區域（x 40～488，y 610～670）逐像素比較 | 沒有差異 |
| 整個畫面逐像素比較 | 只有展開卡的影片畫面（488,156～1256,484）不同 |
| `[ui] layout youtube watch` 的 3 行 | 相同 |

- 頻道列是頭像、`Harbor Notes`、`105位訂閱者`。
- 截圖只拍假資料，不進 repo。
- 判定：通過。

## 2. 驗收 4

### 2.1 為什麼用已登入的帳號

- 未登入的首頁是 `loggedOut=true`，`youtube reply page=home cards=0`，只有 `feedNudgeRenderer`。首頁沒有影片，也沒有 Shorts 區塊（`docs/qa/Y-SHORTS-SHELF.md` 第 2.1 節）。
- 所以未登入時，無法從首頁按 Shorts 卡片。這次用已登入的真的帳號，用 `tools/headless.sh` 開 `browse`。只看 log，真的畫面不截圖。

### 2.2 結果

| 步驟 | log |
|---|---|
| 選第 1 個 Shorts 區塊的第 2 張 | `shelf_focus=0,1` |
| `Enter` | `youtube open video=3AVHh7riP3w`，`player overlay size=card rect=198,104,1152x793` |
| 播放 | `playing id=3AVHh7riP3w ... start_ms=5695` |
| 按「展開」（`tap=233,787`） | `youtube watch open via=expand` |
| 按觀看頁的頻道名稱（`tap=130,905`） | `youtube channel open via=watch` |
| 頻道頁 | `youtube request page=channel`，`channel tabs=[videos,playlists]`，`youtube reply page=channel cards=30 next=true` |
| `Esc` | `player overlay close via=esc`，`youtube channel close page=watch`，焦點回到 `focus=channel` |

- Shorts 卡片沒有頻道名稱與頻道 id（REQ-YT-200）。
- 觀看頁的頻道連結只在 `channel()` 有值時才有（`src/browse_youtube_watch.rs` 約 1273 行）。`channel()` 要頻道名稱不是空的。
- 點名稱後有 `youtube channel open via=watch`，所以觀看頁有頻道名稱，名稱與 id 都來自 `next` 回應。
- log 不印頻道名稱的文字，所以這次沒有記名稱本身。
- 畫格：shown=680，dropped=0，23.20 s。`decode_errors=0`。結束碼 0。
- 帳號在這部影片的觀看紀錄因此改變。
- 判定：通過。

## 沒有驗證的項目

- 驗收 1、2（`cargo test`）看 PR 的 CI。
- 未登入的模式：首頁沒有 Shorts，無法照 issue 的寫法做（第 2.1 節）。
