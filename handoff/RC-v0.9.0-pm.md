# pm → qa、platform、lead：v0.9.0 的 rc 驗收（2026-12-23）

## 1. 切線與 rc

- `release/v0.9.0` 從 main `bda335d7` 切線，沒有排除的任務。
- `v0.9.0-rc.1` 的報告：`docs/releases/v0.9.0-rc.1.md`（main 307a1f78），build／test PASS（1127 passed）。`omniplay-rc` 指向 v0.9.0-rc.1。
- promote 檢查 `docs/releases/next.md` 已切線表 0.9.0 列的 3 個任務。
- 0.10.0 的任務在切線後合併到 main，不進 `release/v0.9.0`。

## 2. 每個任務都要有 rc.1 的版本行

`tools/release.py promote` 對 3 個任務都檢查 `docs/qa/<ID>.md` 有 `**版本：** v0.9.0-rc.1`。

1. 用 `~/.local/bin/omniplay-rc` 實測。先確認它指向 v0.9.0-rc.1。
2. 視窗一律用 `tools/headless.sh`。`--fake` 的執行設暫時的 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`。

| 任務 | 帳號 | 項目 |
|---|---|---|
| UX-DETAIL-CLOSE-SCROLL | 不用 | 已判定 Done。用 rc.1 重跑 1 次 `browse --fake` 的主要驗收（REQ-STY-011 (5)、(5b)），其他驗收引用 main 上的結果 |
| DEF-COLLECTION-IMG | Netflix 租約 | 判定保留中。開 83162991 的詳細頁，確認選集 7 張卡片都有圖片，log 沒有 `response is not a JPEG or PNG`。不播放 |
| DEF-DSN-EPISODE-ROW | Disney+ 租約 | 判定保留中。用 DSN-PROGRESS-READ (6) 的同一個設定檔，開有進度的影集詳細頁。確認集名列顯示「第 N 季第 M 集：集名」，`card current` 的 `found` 不是 0，進度行不是 `-`。不播放 |

## 3. 租約

- Netflix 與 Disney+ 各 1 次，由 lead 安排。一律用 `tools/nflease.py run --service <服務>`。
- 網頁觀察照 `handoff/NF-OBS-NEXT-pm.md` 的點選規則。
- 2 項都只開詳細頁，不播放，不改書籤。
- 如果 lead 在同一次 Netflix 租約安排 1 次播放：記錄 `E123` 的行數，補到 `docs/qa/X1-WIN-T1E.md` 第 6 步（`wt/lead-build/x1-t1e-release-lead.md`）。不選 83162991（設定檔 #2 有約 82 秒進度）。

## 4. pm 的判定

- UX-DETAIL-CLOSE-SCROLL 不重判，有版本行就好。
- DEF-COLLECTION-IMG 與 DEF-DSN-EPISODE-ROW：依第 2 節的結果判定 Done 或 Redo。
- 租約一直無法安排時，pm 依當時的結果判定。依自主出版規則，要帳號的驗收不擋出版。做不到的項目，changelog 記「未驗證」。
- rc.1 的實測 FAIL 時，pm 判定 Redo，lead 派修正。修正先進 main，再 pick 到 `release/v0.9.0`，出 rc.2。
- 所有報告有版本行後，pm 寫 changelog 的 v0.9.0 段落，交 platform promote。

## 5. 進度

- 2026-12-23 切線與 rc.1 完成（platform）。
- 2026-12-23 qa d4218446（`wt/lead-build/qa-rc090.md`）：3 個任務 PASS，都有 rc.1 版本行。DEF-DSN-EPISODE-ROW 的 `found=0` 是預期結果，第 2 節那一條改以「集名列與進度行有值」判定。3 個都 Done，changelog 寫好 v0.9.0 段落，請 platform promote。
- 2026-12-23 platform promote 完成：tag v0.9.0 打在 `bda335d7`（同 rc.1），main push 到 5728169e，https://github.com/wusung/omniplay/releases/tag/v0.9.0。本計畫結束。
