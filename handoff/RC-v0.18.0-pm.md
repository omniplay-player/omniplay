# pm → qa、platform、lead：v0.18.0 的 rc 驗收（2026-12-24）

## 1. 切線與 rc

- `release/v0.18.0` 從 main `d69d90fb` 切線，沒有排除的任務。
- `v0.18.0-rc.1` 的報告：`docs/releases/v0.18.0-rc.1.md`（ef30dd95），build／test PASS。`omniplay-rc` 指向 v0.18.0-rc.1。
- promote 檢查 `docs/releases/next.md` 已切線表 0.18.0 列的 1 個任務。
- 0.19.0 的任務（UX-DETAIL-ANIM、DEF-HOME-UPDATEPAGE 等）在切線後合併到 main，不進 `release/v0.18.0`。

## 2. 驗收

`tools/release.py promote` 檢查 `docs/qa/UX-DETAIL-LINKS.md` 有 `**版本：** v0.18.0-rc.1`。

1. 執行檔用 `~/.local/bin/omniplay-rc`。先確認它指向 v0.18.0-rc.1。
2. 視窗一律用 `tools/headless.sh`。`--fake` 的執行設暫時的 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`。
3. 假資料為主。(9) 用 Netflix 實際資料，向 lead 申請租約，只開詳細頁、人物頁與類型頁，不播放。人物頁不播預告。

| 任務 | issue | 狀態 | 項目 |
|---|---|---|---|
| UX-DETAIL-LINKS | #528 | Merged | 照 REQ-UX-087 與決定 163：(1)～(8) 用假資料，(9) 用 Netflix。詳細頁的演員、導演、編劇、類型、氛圍可以點，開人物頁或類型頁，返回回到詳細頁。類型頁先送 `GetGenreUnifiedEntityId` 取 `categoryId`，再送 `GetBrowsePage`。請求的 `path` 與 `variables` 的鍵和 `docs/qa/NF-OBS-LINKS.md` L2 的表相同。開頁失敗時留在詳細頁。log 不印人名、類型名稱。Disney+ 的名稱照舊，不能點。實測時補記 `GetGenreUnifiedEntityId` 回應的欄位名稱（issue 寫的是假設） |

## 3. pm 的判定

- 依第 2 節的結果判定 Done 或 Redo。
- rc.1 的實測 FAIL 時，pm 判定 Redo，lead 派修正。修正先進 main，再 pick 到 `release/v0.18.0`，出 rc.2。
- 報告有版本行、任務 Done 後，pm 寫 changelog 的 v0.18.0 段落，交 platform promote。

## 4. 進度

- 2026-12-24 切線與 rc.1 完成（platform，main `d69d90fb`，報告 ef30dd95）。
- 2026-12-24 qa v0.18.0-rc.1（014e011e，`wt/lead-build/qa-detail-links.md`）：UX-DETAIL-LINKS FAIL。假資料與人物頁 PASS，類型頁回 `genre category: field categoryId`。pm 判定 Redo。修正進 main 後 pick 到 `release/v0.18.0`，出 rc.2；修正登錄 DEF-GENRE-CATEGORYID，經 0.19.0 目標任務行放行。欄位由 qa 的 NF-OBS-GENREID 觀察。rc.2 的驗收對 UX-DETAIL-LINKS 與 DEF-GENRE-CATEGORYID 各寫 1 份報告，promote 檢查已切線表 0.18.0 列的任務（pm 在 rc.2 前把 DEF-GENRE-CATEGORYID 加進該列）。
- 2026-12-24 DEF-GENRE-CATEGORYID（#546，PR #548）review PASS。pm 把它加進已切線表 0.18.0 列。rc.2 驗收：UX-DETAIL-LINKS 重驗 (9) 類型頁與節目性質頁（Netflix，不播放）；DEF-GENRE-CATEGORYID 驗類型頁開得起來、右欄節目性質只顯示 `isDisplayable` 的項目。2 份報告都要有 `**版本：** v0.18.0-rc.2`。
- 2026-12-24 v0.18.0-rc.2 出版（b87c9daa，報告 c78f0186），pick DEF-GENRE-CATEGORYID。qa 用 omniplay-rc 驗收 2 個任務（項目見上一行），2 份報告都要有 `**版本：** v0.18.0-rc.2`。Netflix 只開詳細頁與類型頁，不播放。
- 2026-12-24 qa v0.18.0-rc.2（b903d2fb，`wt/lead-build/qa-rc0180-rc2.md`）：UX-DETAIL-LINKS、DEF-GENRE-CATEGORYID 都 FAIL。節目性質篩選與 `categoryId` 取得 PASS；類型頁的 `GetBrowsePage` 回 `BAD_REQUEST`。pm 判定 2 個都 Redo，等 lead 的修正，合併到 main 後 pick，出 rc.3。0.19.0 切線也等 v0.18.0 promote。
- 2026-12-24 lead：rc.3 的 Netflix 類型頁重測，同一次租約也做 UX-NAV-GENRE 的 (8)（節目頁、電影頁）。UX-NAV-GENRE 不在 `release/v0.18.0`，(8) 用 main 的執行檔（含 #558），寫在 `docs/qa/UX-NAV-GENRE.md`，不影響 v0.18.0 的判定。
- 2026-12-24 v0.18.0-rc.3 出版（b5411412，報告 0ba37fdc），pick DEF-GENRE-CATEGORYID-R2。qa 用 omniplay-rc 驗收 UX-DETAIL-LINKS（Netflix 類型頁、節目性質頁）與 DEF-GENRE-CATEGORYID，2 份報告都要有 `**版本：** v0.18.0-rc.3`。同一次租約用 main 的執行檔做 UX-NAV-GENRE (8)。不播放。
- 2026-12-24 qa v0.18.0-rc.3（5e602af1）：UX-DETAIL-LINKS、DEF-GENRE-CATEGORYID PASS，2 份報告都有 rc.3 版本行。pm 判定 2 個都 Done，寫 changelog 的 v0.18.0 段落，交 platform 在 `b5411412` promote。UX-NAV-GENRE (8)（main）FAIL，是 0.19.0 的任務，不影響 v0.18.0。
- 2026-12-24 platform promote 完成：tag v0.18.0 打在 `b5411412`（同 rc.3），main 5807be55，https://github.com/wusung/omniplay/releases/tag/v0.18.0。本計畫結束。
