# qa 報告：DEF-SIMILAR-IDS

- **任務：** Netflix 類似影片每部只有 1 張卡片（網頁版 25 張）。和 DEF-TRAILER-NOID 一起合併（`ae538486`）。main 的實測見 `docs/qa/DEF-TRAILER-NOID.md` 與 `docs/qa/UX-DETAIL-SIMILAR.md`，pm 已判定 Done。
- **本報告：** v0.7.0-rc.1 確認 1 次（`handoff/RC-v0.7.0-pm.md` 第 3.2 節）。

## v0.7.0-rc.1 確認

- **判定：** PASS
- **日期：** 2026-12-22 20:44～20:57（r1、r2、r3）
- **版本：** v0.7.0-rc.1（`db917099`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `31af36fd17610953`）
- **租約：** `RC-v0.7.0`（lead 發，到 21:39）。qa 在 21:05 歸還。
- **執行方式：** `tools/nflease.py run -- tools/headless.sh omniplay-rc browse`（主 tree 的工具）。設 `OMNIPLAY_NO_AUDIO=1` 與 `NFVIEW_UI_LAYOUT=1`。視窗 1280x720。
- **開詳細頁：** 搜尋片名，按 `Enter` 2 次。背景的檢查程式在每次 `Enter` 前讀 log 的頁面與焦點，不符就結束 omniplay。這次沒有結束。
- **log：** 寫檔前過濾 `eyJ`、`Bearer` 與 URL 參數。只在 qa scratchpad，不進 repo。

| 次 | 片 | `[catalog] similars` | `similars ready` | layout | 圖片 |
|---|---|---|---|---|---|
| r1 | 83162991（電影） | `n=25` | `count=25 ms=786` | `similar=25:3x9 card=301x308 top=1688` | `failed` 3 行，3 個都是選集的 id（見 `docs/qa/UX-DETAIL-COLLECTION-NF.md`） |
| r2 | 81642096（影集） | `n=25` | `count=25 ms=621` | `similar=25:3x9` | 失敗 0 張 |
| r3 | 81697769（影集） | `n=25` | `count=25 ms=810` | `similar=25:3x9` | 失敗 0 張 |

- 3 部片都有 25 張卡片，和網頁版的 25 張相同。
- `VideoDetailsModalSimilars` 每次開詳細頁 1 次（`similars request` 1 行）。
- r2、r3 沒有 `failed`。r1 的 3 行 `failed` 是選集的 id，原因是 `response is not a JPEG or PNG`，不是 id 無效。log 沒有記類似影片的 id，所以這 3 個 id 是否也在類似影片中，qa 沒有確認。
- 服務對類似影片的 id 回了圖片，所以 id 是有效的。
- 這次沒有點類似影片的卡片。
- license 0 行，E123 0 行。
