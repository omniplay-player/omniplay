# DEF-TRAILER-MANIFEST：Netflix 預告的 manifest 讀不到影片軌

- 日期：2026-12-21
- 交接單：`wt/lead-build/trailer-manifest-triage.md`
- 範圍：讀程式（main `4f2279c9`，`src/` 和 qa 實測的 `ae538486` 相同）、qa 的報告與觀察紀錄。沒有送 Netflix 請求，沒有改 main。

## 1. 結論

- **根因：預告 manifest 的回應是 `manifestVersion` `v4` 的格式，軌的欄位名稱是 camelCase（`videoTracks`、`audioTracks`）。解析用的 `nfsource::from_manifest` 只認 v2 的 snake_case（`video_tracks`），所以在第 1 個欄位就失敗。**
- 錯誤訊息完全符合：`nfsource.rs` 172 行 `req_arr(m, "video_tracks", "manifest")` 找不到鍵，回 `manifest: video_tracks missing`。
- 請求沒有錯。伺服器回了 `result`，`read_reply` 讀到了，錯誤發生在之後的解析。
- 這個風險在設計時已經寫明：`docs/catalog/api.md` 969 行標 **[不確定]**，寫「v4 用 camelCase（例如 `videoTracks`）時，解析會失敗。qa 實測時請確認」。
- `promoVideo.id` 用得對，不是原因。NF-OBS-TRAILER 第 19 項確認網頁版預告 manifest 的 `viewableId` 就是 `promoVideo.id`。

## 2. 依據

| 項目 | 內容 | 來源 |
|---|---|---|
| 請求的版本 | `trailer::manifest_body` 把 `manifestVersion` 設成 `v4`（照網頁版）。正片的 MSL manifest 用 `v2` | `src/trailer.rs` 76 行、`src/msl.rs` 535 行 |
| 網頁版 v4 回應的欄位 | 同一部片 83162991。`result` 下有 `videoTracks[]`、`audioTracks[]`，軌與分段的欄位是 `hasDrmStreams`、`hasDrmProfile`、`streams[].isDrm`、`streams[].drmHeaderId`。另有 `recommendedMedia.audioTrackId`、`maxRecommendedAudioRank` | `docs/qa/NF-OBS-1219.md` 179、203 行 |
| 解析讀的欄位 | `video_tracks[0].streams[]` 的 `content_profile`、`res_h`、`res_w`、`bitrate`、`framerate_value`、`sidx`、網址；`audio_tracks`；`timedtexttracks`；PSSH 在 `video_tracks[0].drmHeader.bytes` | `src/nfsource.rs` 141～330 行、`src/netflix.rs` 422 行 |
| 已經認 camelCase 的地方 | 只有 `trailer::manifest_drm`（判斷加密訊號）同時查 `video_tracks` 與 `videoTracks` | `src/trailer.rs` 283 行 |
| 之前的驗證 | UX-TRAILER-BTN 只用假資料驗過。假資料播公開測試內容，不經過 Netflix manifest 的解析 | `src/trailer.rs` 18～20 行、`docs/qa/UX-TRAILER-BTN.md` |

## 3. 其他差異（不是這次的原因）

- `drmVersion`：網頁版送 `0`，omniplay 送 `25`（照決定 127「先用現有程式的值」）。伺服器沒有因此拒絕。修正時可以一起改成觀察值，由 lead 決定。
- `isUIAutoPlay`：網頁版的自動預告是 `true`，omniplay 是 `false`（lead 決定，使用者按下才播）。這和「按下播放」的行為一致，不用改。
- 沒送的 4 個 `params` 與 `reqId`（`PARAMS_NOT_SENT`、`QUERY_NOT_SENT`）。伺服器回了 `result`，所以不是必要的鍵。

## 4. 修正方向

建議 A：加 v4 的解析。

- 預告 manifest 的回應先轉成 `nfsource::from_manifest` 認得的格式，再照現在的流程走。正片的 v2 解析不動。
- 也可以讓 `nfsource` 直接認 2 種格式。這會改到正片的程式，範圍比較大，不建議。
- `netflix::title_pssh` 也要能從 v4 取得 PSSH，不然加密的預告取不到 license。
- 缺的資料：v4 回應中，分段的網址、編碼（profile）、解析度、位元率、`sidx`、PSSH（`drmHeaderId` 對到哪裡）這些欄位的名稱與層次。觀察紀錄只有 DRM 的鍵（NF-OBS-1219 第 7 點的 13 個鍵）。所以要做第 5 節的診斷。

不建議 B：預告改送正片用的 MSL `licensedManifest` 請求（`manifestVersion` `v2`，`viewableId` 是預告 id）。

- 好處：回應是 v2，現有的解析可以直接用。加密的預告取 license 時，`NetflixLicense` 本來就會用預告 id 送這個請求，另外取得 1 份 v2 的 manifest（`src/netflix.rs` 247、475 行）。
- 壞處：網頁版的預告用 `/playapi/cadmium/manifest/1`（NF-OBS-TRAILER 第 19 項、NF-OBS-TL141）。網頁版有沒有用 `licensedManifest` 取預告，觀察紀錄是 **[不確定]**。這和決定 74、127 不一致，要 lead 決定。

## 5. 診斷（要 lead 核准，需要 1 個租約）

- 程式：`wt/lead-build/trailer-manifest-diag.diff`，基底 `4f2279c9`。只改 `src/trailer.rs`：`netflix_source` 取得 manifest 後，呼叫 `diag_trm` 印出結構，之後照原本的流程。
- 印的內容（`[diag-trm]` 開頭）：
  - `result` 的鍵名。
  - `result` 下每個鍵的結構，最多 5 層。只印鍵名與型別（`string`、`number`、`bool`、`null`）。陣列印長度，再印所有元素的鍵名聯集。
  - 像 id 的鍵名（全是數字，或超過 24 個字元）印成 `<id>`。
  - DRM 布林值的次數，例如 `videoTracks.streams.isDrm=true:3,false:0,other:0`。這決定預告走哪一條路徑。
- 不印：網址、字串與數字的值、challenge、license、片名。
- 不會播放，也不會取 license：解析在 `diag_trm` 之後一樣失敗（`video_tracks missing`），流程停在 license 之前。
- qa 的步驟：`wt/lead-build/trailer-manifest-diag-qa.md`。操作和 `docs/qa/DEF-TRAILER-NOID.md` 的 r2 相同。

## 6. 修正交接單

- lead 決定：採用 A，`drmVersion` 改成觀察值 `0`。
- 交接單：`wt/lead-build/trailer-manifest-fix.md`。

## 7. 診斷結果（2026-12-21）

- qa 在租約中實測 83162991。結果寫在 `wt/lead-build/qa-trailer-manifest-result.md`。license 請求 0 次，E123 0 行。
- `result` 有 47 個上層鍵，包括 `videoTracks`（1 條，9 個分段）、`audioTracks`（2 條，共 6 個分段）、`textTracks`（6 條）、`movieId`、`duration`、`links`。沒有 `video_tracks`，所以第 1 節的根因成立。
- 分段的鍵名是 camelCase：`contentProfile`、`resH`、`resW`、`framerateValue`、`framerateScale`。`bitrate`、`isDrm`、`sidx`（`offset`、`size`）、`urls[]`（`cdnId`、`url`）和 v2 同名。
- 音軌的 `trackType`、`language`、`languageDescription`、`isNative` 和 v2 同名。
- `textTracks[].downloadables` 是空物件，沒有字幕的網址。
- 這段預告沒有加密：
  - 上層與影片軌的 `hasDrmStreams` 都是 false。
  - 影片 9 個分段、音軌 6 個分段的 `isDrm` 都是 false。
  - 回應中沒有 DRM header 本身，只有分段的 `drmHeaderId`。
- 新發現：現有的 `manifest_drm` 會把這份回應判定成「有加密」。原因是 v4 的音軌沒有 `hasDrmStreams` 鍵，以及分段有 `drmHeaderId` 鍵。修正交接單第 3 節列出建議的規則，要 lead 決定。
