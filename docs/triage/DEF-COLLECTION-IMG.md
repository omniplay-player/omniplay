# DEF-COLLECTION-IMG：選集卡片 3 張圖片解碼失敗

- 日期：2026-12-22
- 交接單：`wt/lead-build/collection-img-triage.md`
- 範圍：讀程式（main `e16b89cd`）、qa 與使用者的 log（只讀，過濾 token 類字串）、直接取 3 張圖片（公開 CDN，沒有帶 cookie）。沒有送 Netflix 的目錄請求，不用租約。

## 1. 結論

- **3 張圖片都是 WebP。** omniplay 的縮圖解碼只支援 JPEG 與 PNG，所以 `sniff` 判定失敗。
- 原因是選集的查詢 `PreviewModalVideoTitleGroup` 沒有指定圖片格式，服務用預設的 WebP。
  - 網頁版這個查詢的 `variables` 本來就沒有 `opaqueImageFormat`（`docs/catalog/api.md` 1034 行），omniplay 照網頁版送。
  - 類似影片（`VideoDetailsModalSimilars`）與預告清單送 `opaqueImageFormat: "JPG"`（決定 140 補充），所以拿到 JPEG。
- **選集的 7 張其實都是 WebP。** 另外 4 張有圖片，是因為縮圖快取的 key 只有片 id 與尺寸。這 4 個 id 先前在類似影片取過 JPEG，選集直接用快取（`disk hit`）。
- 選錯 URL 不是原因：URL 對應正確的片，服務回 200。
- 其他頁面沒有同樣的失敗。所有 log 中 `not a JPEG or PNG` 只有這 3 個 id。

## 2. 3 張圖片的實際內容

用 qa log 中的圖片網址（CDN 路徑，沒有 query）直接取。只記下列項目：

| 片 id | HTTP | Content-Type | 長度（bytes） | 前 16 bytes | 格式 |
|---|---|---|---|---|---|
| 81033445 | 200 | `image/webp` | 23490 | `52494646ba5b00005745425056503820` | WebP（VP8 有損），341x192 |
| 81033473 | 200 | `image/webp` | 19216 | `52494646084b00005745425056503820` | WebP（VP8 有損），341x192 |
| 60024788 | 200 | `image/webp` | 19342 | `52494646864b00005745425056503820` | WebP（VP8 有損），341x192 |

- 前 16 bytes 是 `RIFF` + 長度 + `WEBPVP8 `。
- 網址的路徑結尾是 `.webp`。
- 圖片在 scratchpad 檢查完後刪除，沒有進 repo。

## 3. 依據

| 項目 | 內容 | 來源 |
|---|---|---|
| 解碼只認 JPEG、PNG | `sniff` 只認 `FF D8 FF` 與 PNG 標頭。`image` crate 的 features 只有 `jpeg`、`png` | `src/poster.rs` 300～308 行、`Cargo.toml` 32 行 |
| 選集查詢的 `variables` | 5 個鍵，沒有 `opaqueImageFormat` | `src/catalog.rs` 1983～1996 行（`title_group_body`） |
| 類似影片的 `variables` | `opaqueImageFormat: "JPG"` | `src/catalog.rs` 1956～1970 行（`similars_body`） |
| 選集卡片的圖片 | `entity_image` 取 entity 中名稱有 `art` 或 `image` 的欄位的 `url`、`width`、`height`。這次是 `boxart` | `src/catalog.rs` 2256～2267 行 |
| 快取的 key | `<片 id>_<寬>x<高>`，和圖片的來源、格式無關 | `src/poster.rs` 30～40 行 |
| 另外 4 張的來源 | 70129020、70297628、83163001 的 `fetch` 都出現在 `similars n=25` 之後。選集裡是 `disk hit` | qa 的 log（`noid/nf-r2.log`、`noid/r1.log`） |
| PR #424 的不確定事項 | 「`boxart` 是 WEBP 時，卡片沒有圖片」 | `docs/test-reports/UX-DETAIL-COLLECTION-NF.md` 91 行 |

## 4. 其他頁面

- 搜尋 qa 與使用者所有的 log：`not a JPEG or PNG` 只出現在這 3 個 id，每次都在 `titlegroup n=7` 之後。
- 首頁與詳細頁的背景圖用 Falcor 的 `boxarts ... "jpg"` path。類似影片與預告清單送 `"JPG"`。這些頁面都拿到 JPEG。
- 選集是唯一沒有指定格式的圖片來源。

## 5. 修正方向

### 5.1 建議：縮圖加上 WebP 解碼

- `Cargo.toml`：`image` 的 features 加 `webp`。用的是純 Rust 的 `image-webp`，本機的 registry 已經有。
- `src/poster.rs`：
  - `sniff` 認 `RIFF` + 第 8～11 bytes 是 `WEBP`，傳回 `webp`。
  - `decode` 用 `image::ImageFormat::WebP`。
  - 磁碟快取的副檔名加 `webp`。要改 `is_cache_name` 與 `disk_read` 的副檔名清單。
  - 寫入時刪除同一個 key 其他 2 種副檔名的檔案。531 行現在只處理 jpg 與 png 互換。
  - 錯誤訊息改成「response is not a JPEG, PNG or WebP」。
- 選集的查詢不改，照網頁版（決定 74）。
- 圖片不屬於加密內容，用 libav 以外的解碼器也沒有限制（決定 59 只規範影音）。

### 5.2 不建議：選集查詢加 `opaqueImageFormat: "JPG"`

- 網頁版這個查詢沒有這個變數。加上去是網頁版不送的欄位（決定 74）。
- 這是 persisted query。服務收到沒有宣告的變數時，可能整個查詢失敗，選集區塊就不顯示（**[不確定]**，沒有實測）。

### 5.3 之後可以考慮（不在本缺陷範圍）

- 加上 WebP 後，類似影片與預告清單可以改回網頁版的 `"WEBP"`（決定 140 補充的理由就不存在）。要不要改，由 lead 決定。

## 6. 驗收

1. `cargo test` 全部通過，包括下列新測試：
   - (a) `sniff` 認 WebP 標頭，傳回 `webp`。
   - (b) 1 張小的 WebP（測試中用 `image` 產生，或放 1 個幾百 bytes 的 fixture）解碼成功，尺寸正確。
   - (c) 磁碟快取：寫入 WebP 後，`disk_read` 讀得到。同一個 key 先寫 JPEG 再寫 WebP 時，只留下 1 個檔案。
   - (d) 不是圖片的回應（例如 HTML）仍然失敗，訊息是新的文字。
2. `cargo build --release` 沒有新的警告。`Cargo.lock` 只多 `image-webp` 與它的相依套件。
3. qa 實測（Netflix，和 UX-DETAIL-COLLECTION-NF 相同的租約做法）：
   - 用新的暫時 `XDG_CACHE_HOME`（空的縮圖快取），開 83162991 的詳細頁。
   - 選集 7 張都有圖片。log 有 7 行 `[poster] fetch key=<id>_342x192`，沒有 `failed`。

## 7. 一行試播

```
cargo test --release --lib -- poster
```
