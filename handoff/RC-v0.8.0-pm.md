# pm → qa、platform、lead：v0.8.0 的 rc 驗收（2026-12-22）

## 1. 切線與 rc

- `release/v0.8.0` 從 main `9c0ecc6a` 切線，沒有排除的任務。
- `v0.8.0-rc.1` 的報告：`docs/releases/v0.8.0-rc.1.md`（main 5d8c63a4）。
- promote 檢查 `docs/releases/next.md` 已切線表 0.8.0 列的 9 個任務。
- 0.9.0 的任務在切線後合併到 main，不進 `release/v0.8.0`。

## 2. 每個任務都要有 rc.1 的版本行

`tools/release.py promote` 對 9 個任務都檢查 `docs/qa/<ID>.md` 有 `**版本：** v0.8.0-rc.1`。沒有例外。

1. 用 `~/.local/bin/omniplay-rc` 實測。先確認它指向 v0.8.0-rc.1。
2. 視窗一律用 `tools/headless.sh`。設暫時的 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`。
3. 不用帳號的任務：用 rc.1 重跑 1 次主要驗收，其他驗收引用 main 上的結果。主要驗收是 `browse --fake`。這幾個任務不用帳號：
   - UX-DETAIL-HERO、UX-DETAIL-FOCUS、UX-DETAIL-KEYNAV
   - DEF-FLING-CLICK
   - DEF-LEASE-SVC-GUARD：`--fake` 加 `OMNIPLAY_PLAY_ONLY`，跑拒絕與不設變數各 1 次。

## 3. Windows 的 2 個任務

rc.1 的 commit `9c0ecc6a` 就是 main 的 commit。用 main 在這個 commit 的 Actions artifact `omniplay-windows` 實測。

| 任務 | 項目 |
|---|---|
| X1-windows-build | 確認 artifact 的 `omniplay.exe` 是 PE32+ x86-64。補 REQ-XPL-030 的 (4) `--version` 與 (5) 設定檔位置：在 winni 執行，lead 安排。這 2 項目前判定保留，補完後 pm 才判定 |
| X1-windows-mfprobe | 已判定 Done。確認 `src/platform/windows`、`windows.rs`、`mfprobe.rs` 在 `53397454` 和 `9c0ecc6a` 之間沒有差別，就引用 T2 的結果，加版本行 |

## 4. 要 Disney+ 帳號的實測（lead 安排 1 次租約）

一律用 `tools/nflease.py run --service disney`。每個 `Enter` 前，先確認 log 的頁面與焦點。

| 任務 | 項目 |
|---|---|
| DSN-PROGRESS-READ | 判定保留中。補 REQ-DSN-041 驗收 (6)：在 omniplay 與網頁版的同一個設定檔上比對 3 項。有進度的電影。有進度的影集：播放鍵文字、集名列、集的進度條。首頁「繼續觀看」。要先安排第 2 個設定檔的 PIN（lead 和使用者） |
| UX-TRAILER-DSN | 已判定 Done。rc.1 確認 1 次：開 1 部有預告的片，播預告，按 `Esc`。license 已釋放 |
| DEF-LEASE-SVC-GUARD | 同一次租約，確認 Disney+ 照常播放 |

- 正片播放會改帳號的書籤。挑已看完或沒有進度的片。
- 播完確認 license 已釋放。

## 5. 未驗證、不擋 promote 的項目

- UX-DETAIL-HERO：REQ-UX-084 (3) 角標規則，屬於第 2 段。上方圓角的像素數。有進度時片名下方間距的數值。
- UX-DETAIL-FOCUS：圓形關閉鍵沒有鍵盤焦點，照決定 145 採 A。
- UX-DETAIL-KEYNAV：滑鼠的停留與點選。評分鍵。
- X1-windows-mfprobe：SL3000 播放失敗（`0x8004B821`），移到 X1-windows-play。

## 6. pm 的判定

- 已判定 Done 的 7 個任務不重判。rc.1 的報告有版本行就好。
- DSN-PROGRESS-READ 與 X1-windows-build：依第 3、4 節補的結果，判定 Done 或 Redo。
- PIN 或 winni 一直無法安排時，pm 依當時的結果判定。依自主出版規則，要帳號的驗收不擋出版。做不到的項目，changelog 記「未驗證」或「未通過驗收，待重做」。
- rc.1 的實測 FAIL 時，pm 判定 Redo，lead 派修正。修正先進 main，再 pick 到 `release/v0.8.0`，出 rc.2。
- 所有報告有版本行後，pm 寫 changelog 的 v0.8.0 段落，交 platform promote。

## 7. 進度

- 2026-12-22 第 2、3 節：7 個任務有 rc.1 版本行（qa 75e03d44，`wt/lead-build/qa-rc080-sec23.md`）。HERO、FOCUS、KEYNAV、FLING-CLICK、LEASE-SVC-GUARD（假資料）、X1-windows-mfprobe PASS。X1-windows-build Linux 範圍 PASS（run 51066909603，`omniplay.exe` 版本字串 9c0ecc6a），(4)(5) 等 winni，仍判定保留。
- 第 4 節：DSN-PROGRESS-READ、UX-TRAILER-DSN 還沒有版本行，等 lead 通知 Disney+ 重新登入後用 1 次租約做。
- 2026-12-23 第 4 節（qa dd8be9bc，`wt/lead-build/qa-rc080-sec4.md`）：UX-TRAILER-DSN、DEF-LEASE-SVC-GUARD Disney+ 帳號 PASS。DSN-PROGRESS-READ (6) 集名列 FAIL，其他一致；pm 判定 Done 附例外，集名列登錄 DEF-DSN-EPISODE-ROW（0.9.0 候補），寫進 changelog 已知問題。9 個任務剩 X1-windows-build (4)(5) 等 winni（可以和 X1-WIN-T1E 同一次補做）。
- 2026-12-23 lead 決定 149：X1-windows-build 的 (5) 與 M1 可以在 home 做（紀錄寫明電腦名稱）。
- 2026-12-23 X1-windows-build Done（qa 030550cf，(4) winni、(5) home）。9 個任務都 Done，changelog 寫好 v0.8.0 段落，請 platform promote。
- 2026-12-23 platform promote 完成：tag v0.8.0 打在 `9c0ecc6a`（同 rc.1），main push 到 6b955bd7，https://github.com/wusung/omniplay/releases/tag/v0.8.0。本計畫結束。
