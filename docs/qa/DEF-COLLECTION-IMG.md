# qa 報告：DEF-COLLECTION-IMG

- **Issue：** #452（PR #454）
- **合併 commit：** `3f55b919`（0.9.0）
- **版本：** v0.9.0-rc.1（`bda335d7`）
- **執行檔：** `~/.local/bin/omniplay-rc`（32505408 bytes，sha256 開頭 `ee6812bc70649a02`，`--version` 印 `omniplay 0.1.0 (bda335d7)`）。`bda335d7` 包含本任務。
- **日期：** 2026-12-23 08:48～08:55
- **方式：** `handoff/RC-v0.9.0-pm.md` 第 2 節。Netflix 租約 DEF-COLLECTION-IMG（lead 發，08:46～09:16），08:56 歸還。開 83162991 的詳細頁，確認選集 7 張卡片的圖片。不播放。單元測試引用 platform 的測試報告 `docs/test-reports/DEF-COLLECTION-IMG.md`。
- **執行環境：** `tools/nflease.py run -- tools/headless.sh ~/.local/bin/omniplay-rc browse`。設 `OMNIPLAY_NO_AUDIO=1` 與 `NFVIEW_UI_LAYOUT=1`。
- **檢查腳本：** 背景程式在每個 `Enter` 前讀 log 的頁面與焦點，不符就結束 omniplay。出現 `play request` 或 `license request` 也結束。開到別的片的詳細頁也結束。2 次執行都沒有結束。

## 結果：PASS

| 條件 | log 或步驟 | 結果 |
|---|---|---|
| (a) `sniff` 認得 WebP | `poster::tests::sniff_formats` ok（platform 的報告） | PASS |
| (b) WebP 解碼與尺寸 | `poster::tests::webp_decodes` ok | PASS |
| (c) 磁碟快取的 WebP 取代其他副檔名 | `poster::tests::webp_replaces_other_formats_on_disk` ok | PASS |
| (d) 不是圖片的回應失敗 | `non_image_response_fails`、`non_image_is_not_stored` ok | PASS |
| `Cargo.lock` | 只多 `image-webp` 0.2.5（platform 的報告） | PASS |
| 帳號：選集 7 張都有圖片 | 見下方 | PASS |
| 帳號：沒有 `response is not a JPEG or PNG` | 2 次執行都是 0 行。`[poster] failed` 也是 0 行 | PASS |
| 沒有播放 | `play request`、`license request`、`E123`、`Quota` 都是 0 行 | PASS |

## 帳號實測

- 搜尋「福音戰士新劇場版：序」，按 `Enter` 2 次：`page=details open id=83162991 kind=movie`。
- `page=details collection ready count=7`，版面行 `collection=7:3x3`。
- c1（第 1 次）：
  - v0.7.0-rc.1 失敗的 3 張這次都取得了：
    - `fetch key=60024788_342x192 bytes=19342`
    - `fetch key=81033445_342x192 bytes=23490`
    - `fetch key=81033473_342x192 bytes=19216`
  - 3 張的磁碟快取副檔名都是 `.webp`。其他 342x192 的快取是 `.jpg`（59 個）。
  - 83162991、70129020、70297628 的 342x192 是 `disk hit`。83163001 在 c1 沒有捲到。
- c2（第 2 次）：7 張都是 `disk hit … _342x192`，多捲 4 格看第 2 排。
- 截圖（判讀後刪除，不進 repo）：
  - 第 1 排 3 張：影集 1995、電影 1997、電影 1998，都有圖片。
  - 第 2 排 3 張與第 3 排 1 張：2007、2009、2012、2021，都有圖片。

## 其他

- 83162991 的播放鍵是「接續播放」，進度行 `0 分鐘/101 分鐘`。這是 X1-WIN-T1E 在設定檔 #2 留下的約 82 秒。本次沒有播放，書籤沒有改。
- 這 2 次只開詳細頁，不是 X1-WIN-T1E 第 6 步要的播放。那一步的 E123 確認仍待下 1 次 Netflix 播放。
