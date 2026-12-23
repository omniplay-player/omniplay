# qa 報告：UX-KIND-LABEL-NF

- **Issue：** #522（PR #524）
- **合併 commit：** `12bccfcb`（0.15.0）。測試報告 commit `64458d3d`。
- **執行檔：** main `12bccfcb` 用 `git archive` 取出後 build（32603768 bytes）。對照是 `omniplay-rc`（v0.14.0-rc.1，`8c028fb5`，有 UX-HOVERCARD-NF，沒有本任務）。
- **日期：** 2026-12-24
- **判定：** PASS（假資料）。Netflix 的實際資料沒有驗證，本次不用租約。

## 方式

- 指令：主 tree 的 `tools/headless.sh` 加 `browse --fake <12bccfcb 的 tests/fixtures/browse>`。每次執行都設暫時的 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`，加 `NFVIEW_UI_LAYOUT=1` 與 `OMNIPLAY_NO_AUDIO=1`。
- Netflix：選設定檔後按 9 次 `Down` 到「卡片測試」排（#9）。滑鼠依序停在 5 張卡片，每張 3 秒後截圖。
- Disney+：按 13 次 `Down` 到 Disney+ 的「影集」排（#13）。滑鼠停在第 1、2 張卡片。
- 新版與對照用同一個腳本。截圖看完刪除，不進 repo。

## 結果

卡片第 1 行（log 的 `[ui] card facts`，和截圖相同）：

| 卡片 | 對照（rc.1） | 新版 |
|---|---|---|
| Netflix 89303 影集，有進度 | `影集` | `節目` |
| Netflix 89305 影集 | `影集　1 季` | `節目　1 季` |
| Netflix 89302 影集，有進度 | `影集` | `節目` |
| Netflix 89301 電影，有進度 | `電影　1 小時 30 分鐘` | 相同 |
| Netflix 89304 電影 | `電影　[普遍級]　1 小時 40 分鐘` | 相同 |
| Disney+ 影集（假資料第 3 部） | `影集　[普遍級]　2 季` | 相同 |
| Disney+ 影集（假資料第 7 部） | `影集　[普遍級]　2 季` | 相同 |

| 驗收條件（issue #522） | 結果 | 判定 |
|---|---|---|
| 1. Netflix 影集寫「節目」，電影仍是「電影」 | 3 張 Netflix 影集都是「節目」。2 張電影的文字與對照相同，截圖逐位元相同 | PASS |
| 2. Disney+ 影集仍是「影集」 | 2 張 Disney+ 影集都是「影集」 | PASS |
| 3. 首頁列名稱、詳細頁、播放器控制列不變 | 頂端列的「節目」、Disney+ 的「影集」排名稱不變。Disney+ 區展開前的截圖與對照逐位元相同。`kind_word`、`facts_text` 只在 `browse_home.rs` 的卡片文字中使用，詳細頁與播放器沒有呼叫 | PASS |
| 4. 卡片高度、版面不變 | 每張卡片展開完成時的 `[ui] layout card` 與對照相同（`card=…,341,358`）。只有展開途中 1 個影格的寬高差 1 px，是動畫取樣的時間不同 | PASS |
| 5、6. 測試、clippy、regress | platform 報告：`kind_word_per_service` ok，passed 1148＋31，clippy 通過，regress `pass=16 diff=0` | PASS（platform） |

## 沒有驗證的項目

- Netflix 的實際資料。文字只依服務與種類決定，不讀服務回傳的欄位。下次有 Netflix 租約時，只開首頁，展開 1 部影集，確認寫「節目」。

## v0.15.0-rc.1

- **版本：** v0.15.0-rc.1（`fc0977db`）
- 執行檔：`omniplay-rc`，`--version` 是 `fc0977db`。`12bccfcb` 與 `fc0977db` 的 `src`、`tests`、`cdm`、`Cargo.*`、`build.rs` 相同。
- 一行試播：方式和上面相同，假資料，不用租約。
  - Netflix 影集 3 張：「節目」、「節目　1 季」、「節目」。
  - Netflix 電影 2 張：「電影　1 小時 30 分鐘」、「電影　[普遍級]　1 小時 40 分鐘」。
  - Disney+ 影集 2 張：「影集　[普遍級]　2 季」。
  - 展開完成時的 `[ui] layout card` 與 `12bccfcb` 相同。
- rc=0，沒有 panic。
- 判定：PASS（假資料）。
