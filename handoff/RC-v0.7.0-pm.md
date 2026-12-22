# pm → qa、platform、lead：v0.7.0 的 rc 驗收（2026-12-22）

## 1. 切線與 rc

- `release/v0.7.0` 從 main `db917099` 切線。`v0.7.0-rc.1` 的報告：`docs/releases/v0.7.0-rc.1.md`（commit e1c04b3a）。
- promote 檢查 `docs/releases/next.md` 已切線表 0.7.0 列的 19 個任務。rc 報告的任務清單用分支名稱，和本列不同時，以本列為準：
  - `UX-TRAILER-BTN-NOID` 是 DEF-TRAILER-NOID 與 DEF-SIMILAR-IDS。
  - `UX-TRAILER-BTN-MANIFEST` 是 DEF-TRAILER-MANIFEST。
- 0.8.0 的任務在切線後合併到 main，不進 `release/v0.7.0`。

## 2. 每個任務都要有 rc.1 的版本行

`tools/release.py promote` 對 19 個任務都檢查 `docs/qa/<ID>.md` 有 `**版本：** v0.7.0-rc.1`。沒有例外。

1. 用 `~/.local/bin/omniplay-rc` 實測。先確認它指向 v0.7.0-rc.1。
2. 視窗一律用 `tools/headless.sh`。設暫時的 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`。
3. 不用帳號的任務：用 rc.1 重跑 1 次主要驗收，其他驗收引用 main 上的結果。主要驗收是 `browse --fake` 或 `test-play`。
4. 這幾個任務不用帳號：
   - UX-CONTEXT-MENU-BROWSE、UX-CONTEXT-MENU-PLAYER
   - UX-DETAIL-FILL、UX-DETAIL-COLLECTION、UX-DETAIL-EPROWS、UX-DETAIL-WEBTEXT
   - UX-FLICK-SNAP
   - DEF-BROWSE-SIGTERM、DEF-PLAY-SIGTERM-HIDDEN
5. 下面 3 個任務沒有自己的 qa 報告，要新建檔案：
   - DEF-SIMILAR-IDS：和 DEF-TRAILER-NOID 一起實測（#387）。新建報告，引用 `docs/qa/DEF-TRAILER-NOID.md` 的類似影片 id 結果，再用第 3 節的 rc.1 確認補版本行。
   - DEF-DETAIL-RIGHTCOL-NF、DEF-PAUSE-EXPIRE：直接用 rc.1 實測，見第 3 節。

## 3. 要 Netflix 帳號的實測（lead 安排租約）

### 3.1 還沒判定的 4 個任務

直接用 rc.1 實測。結果同時算 main 的驗收與 rc.1 的版本行。

| 任務 | issue | 項目 |
|---|---|---|
| UX-DETAIL-COLLECTION-NF | #422 | 83162991 的選集：卡片數、請求次數、圖片 |
| UX-TRAILER-LIST | #423 | 81697769 的預告清單：trailers 的 key、項目數（3）、請求次數；播 1 個預告 |
| DEF-DETAIL-RIGHTCOL-NF | #429 | 照 `wt/lead-build/qa-batch-1221.md` 第 3 項：81642096 的右欄、`[catalog] detailmodal right` 的個數、進度「8 分鐘/23 分鐘」、1 部電影的「電影性質」 |
| DEF-PAUSE-EXPIRE | #444 | 照 `qa-batch-1221.md` 第 8 項：`NFVIEW_INJECT_EXPIRED=resume`，播 30 秒，暫停 10 秒，再播放 |

### 3.2 已判定 Done 的 Netflix 任務：rc.1 確認 1 次

在 main 上已用帳號實測過。用同一次租約確認 1 次：

| 任務 | 項目 |
|---|---|
| UX-DETAIL-FILL-NF、UX-DETAIL-SIMILAR、DEF-SIMILAR-IDS | 開 1 部片的詳細頁：資料都有填，類似影片的 id 都是有效的 |
| UX-TRAILER-BTN、DEF-TRAILER-NOID、DEF-TRAILER-MANIFEST | 同一個詳細頁播預告：預告不加密，license 0 次 |

### 3.3 規則

- 正片播放會改帳號的書籤。挑已看完或沒有進度的集。
- 播完確認 license 已釋放。E123 要是 0 行。
- 同一次租約可以順便做 `handoff/NF-OBS-NEXT-pm.md` 還沒做的網頁觀察：第 12e、61、63、64、65 項。這些項目只開網頁，不播放。只點卡片的資訊區或展開鍵，不點海報。

## 4. 未驗證、不擋 promote 的項目

- REQ-UX-075 的 3 項。
- NF-OBS-NEXT 第 59 項。
- UX-TRAILER-BTN 的 review N1：加密預告的 license 檢查。沒有樣本。
- DEF-TRAILER-MANIFEST 的位元率單位。
- REQ-UX-078 (6)：要帳號，用第 3.2 節同一個詳細頁比對。沒有做到時記「未驗證」。
- 使用者桌面上的手感（UX-FLICK-SNAP、右鍵選單）。使用者沒有確認時記「未驗證」。

## 5. pm 的判定

- pm 已判定 Done 的任務不重判。rc.1 的報告有版本行就好。
- 第 3.1 節的 4 個任務，pm 依 rc.1 的結果判定 Done 或 Redo。
- rc.1 的實測 FAIL 時，pm 判定 Redo，lead 派修正。修正先進 main，再 pick 到 `release/v0.7.0`，出 rc.2。
- 所有報告有版本行後，pm 寫 changelog 的 v0.7.0 段落，交 platform promote。

## 6. 進度

- 2026-12-22 第 2 節：9 個任務有 rc.1 版本行，都 PASS（qa `wt/lead-build/qa-rc1-sec2-result.md`，執行檔 sha256 開頭 `31af36fd`）。和 main 的差別都是後續任務的改動，條件仍成立。
- 2026-12-22 第 3 節：3.1 的 4 個任務 PASS，pm 判定 Done；3.2 的 6 個任務 PASS（qa 6922e2de，`wt/lead-build/qa-rc070-sec3-result.md`）。REQ-UX-078 (6) 沒有做，記「未驗證」。
- 19 個任務都有 rc.1 版本行，都是 Done。changelog 已寫 v0.7.0 段落，交 platform promote。
