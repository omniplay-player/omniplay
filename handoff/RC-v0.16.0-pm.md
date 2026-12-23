# pm → qa、platform、lead：v0.16.0 的 rc 驗收（2026-12-24）

## 1. 切線與 rc

- `release/v0.16.0` 從 main `055ec553` 切線，沒有排除的任務。
- `v0.16.0-rc.1` 的報告：`docs/releases/v0.16.0-rc.1.md`（919d3873），build／test PASS（1158+31 passed）。`omniplay-rc` 指向 v0.16.0-rc.1。
- promote 檢查 `docs/releases/next.md` 已切線表 0.16.0 列的 1 個任務。
- 0.17.0 的任務在切線後合併到 main，不進 `release/v0.16.0`。

## 2. 驗收

`tools/release.py promote` 檢查 `docs/qa/DEF-EP-UNRELEASED.md` 有 `**版本：** v0.16.0-rc.1`。

1. 執行檔用 `~/.local/bin/omniplay-rc`。先確認它指向 v0.16.0-rc.1。
2. 視窗一律用 `tools/headless.sh`。`--fake` 的執行設暫時的 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`。
3. 假資料為主。要用 Netflix 實際資料時向 lead 申請租約，只開詳細頁，不播放。

| 任務 | issue | 狀態 | 項目 |
|---|---|---|---|
| DEF-EP-UNRELEASED | #525 | Merged | 照 REQ-UX-071（sa 20f9dbf2）與決定 157、159、163、166：(1) 集清單用網頁版的 GraphQL（`PreviewModalEpisodeSelector`、`PreviewModalEpisodeSelectorSeasonEpisodes`），切換季只送 1 次；(2) 還沒上線的集（`isAvailable` 或 `isPlayable` 是 false）排在最後，畫上線日（`availabilityDateMessaging`），不畫長度，不能播放；(3) 1 季超過 30 集時這一季用 Falcor，log 有 `fallback=falcor`；(4) 決定 166 的片尾位置；(5) 補驗 UX-CONTEXT-MENU-BROWSE 的 REQ-UX-075 (3)：還沒上線的集，右鍵與選單鍵都不開選單 |

## 3. pm 的判定

- 依第 2 節的結果判定 Done 或 Redo。
- rc.1 的實測 FAIL 時，pm 判定 Redo，lead 派修正。修正先進 main，再 pick 到 `release/v0.16.0`，出 rc.2。
- 報告有版本行、任務 Done 後，pm 寫 changelog 的 v0.16.0 段落，交 platform promote。

## 4. 進度

- 2026-12-24 切線與 rc.1 完成（platform，main `055ec553`，報告 919d3873）。
- 2026-12-24 qa：v0.16.0-rc.1 PASS（25af2dd8，決定 166 的片尾位置沒有實測）。pm 判定 DEF-EP-UNRELEASED Done，寫 changelog 的 v0.16.0 段落，交 platform 在 `055ec553` promote。
- 2026-12-24 platform promote 完成：tag v0.16.0 打在 `055ec553`（同 rc.1），main 381227e2，https://github.com/wusung/omniplay/releases/tag/v0.16.0。本計畫結束。
