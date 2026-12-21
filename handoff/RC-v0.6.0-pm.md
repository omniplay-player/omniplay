# pm → qa、platform、lead：v0.6.0 的 rc 驗收（2026-12-21）

## 1. 切線與 rc

- `release/v0.6.0` 從 main `ac350aa6` 切線。`v0.6.0-rc.1` 的報告：`docs/releases/v0.6.0-rc.1.md`。
- promote 檢查 `docs/releases/next.md` 已切線表 0.6.0 列的 26 個任務。rc 報告的任務清單和本列不同時，以本列為準。
- 0.7.0 的任務在切線後合併到 main，不進 `release/v0.6.0`。

## 2. 每個任務都要有 rc.1 的版本行

`tools/release.py promote` 對 26 個任務都檢查 `docs/qa/<ID>.md` 有 `**版本：** v0.6.0-rc.1`。沒有例外。

1. 用 `~/.local/bin/omniplay-rc` 實測。視窗一律用 `tools/headless.sh`，暫時的 `HOME` 與 XDG 變數。
2. 不用帳號的任務：用 rc.1 重跑 1 次主要驗收（`browse --fake` 或 `test-play`），其他驗收引用 main 上的結果。
3. 已在 v0.5.0 出版的 2 個任務（DEF-NAVBAR-HIGHLIGHT、DEF-BACK-SHRINK）：加版本行，引用 v0.5.0-rc.3 的結果，不用重跑。
4. 沒有 qa 報告的任務，新建檔案，寫短的確認：
   - DOC-AUDIO-PREF-LIMIT：rc.1 的 `docs/usage.md` 有這個任務加的段落。
   - TD-NF-FETCHMORE-ID：rc.1 的 commit 上，這個任務的測試存在並通過（`docs/releases/v0.6.0-rc.1.log` 中找得到）。

## 3. 要 Netflix 帳號的確認（1 次租約，lead 安排）

在 main 上已用帳號實測過。rc.1 只確認 1 次：

| 任務 | 項目 |
|---|---|
| TD-NF-HOME-PINOT、DEF-NF-PINOT-NOCACHE、DEF-NF-PINOT-GATE、DEF-NF-PINOT-FETCHMORE | 首頁讀到 Pinot 的排，log 沒有 `pinot failed` |
| DEF-PLAY-OPENS-DETAIL、DEF-BILLBOARD-UNAVAILABLE | 主打區或卡片 ▶ 直接播放 1 集，約 20 秒後 `Esc` |
| NF-AUDIO-PREF | 同 1 次播放：音軌照設定檔的偏好 |
| DEF-SEEK-SHRINK | 同 1 次播放：跳轉 1 次 |

- 播完確認 license 已釋放。E123 0 行。
- 同一次租約順便做 `handoff/NF-OBS-NEXT-pm.md` 還沒做的項目（第 54 項遇到主打季時）。

## 4. 未驗證、不擋 promote 的項目

- 使用者桌面上的手感：平滑捲動、撥動捲動、滾輪慣性、卡片展開速度（UX-SMOOTH-SCROLL、UX-FLICK-SCROLL、DEF-WHEEL-SMOOTH、DEF-WHEEL-INERTIA、DEF-DIALOG-SPEED）。使用者沒有確認時記「未驗證」。
- UX-LOADING 驗收 (7)（和網頁版的載入畫面比較）：等 NF-OBS-NEXT 第 11 項。
- 主打區是季或還沒上線的 Netflix 實測（DEF-BILLBOARD-UNAVAILABLE）：沒有遇到時記「未驗證」。

## 5. pm 的判定

- pm 已判定 Done 的任務不重判。rc.1 的報告有版本行就好。
- rc.1 的實測 FAIL 時，pm 判定 Redo，lead 派修正。修正先進 main，再 pick 到 `release/v0.6.0`，出 rc.2。
- 所有報告有版本行後，pm 寫 changelog 的 v0.6.0 段落（含決定 128 的已知限制），交 platform promote。
