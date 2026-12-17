# R-UXTRAILER 研究：選片畫面的預告片

- issue：#348。需求：`docs/requirements/ux-flow.md` REQ-UX-009、`docs/requirements/browse.md` REQ-BRW-020。使用者需求：`handoff/USER-UX-CARD.md`。範圍：lead 決定 96 第 4 點。
- 前一份研究：`docs/ux-flow/research.md`（R-UXDATA）、`docs/ux-flow/research-nav.md`（R-UXNAV）。本文件沿用它們的用詞。
- 本研究沒有對 Netflix 或 Disney+ 送請求，沒有播放，沒有開瀏覽器，沒有讀 `~/.config/omniplay/`。
- 網頁版的行為只引用 qa 的觀察紀錄。紀錄沒有的項目標 **[待觀察]**，列在第 7 節。

## 來源與用詞

| 代號 | 意思 |
|---|---|
| obs | qa 觀察紀錄 `docs/qa/R-UXDATA-obs.md`。行號是這個檔的行號 |
| UX-OBS-1、UX-OBS-2 | qa 觀察紀錄 `docs/qa/UX-OBS-1.md`、`docs/qa/UX-OBS-2.md` |
| 程式碼 | 本分支的 omniplay 程式碼，基底 1e958a78。行號是這個 commit 的行號 |
| 附加元件 | 開源專案 https://github.com/CastagnaIT/plugin.video.netflix ，commit 7accc24（2025-08-24）。路徑省略 `resources/lib/` |
| SG | Kodi 附加元件 `slyguy.disney.plus` 0.20.34，和 `docs/disney/research.md` 0.1 節同一個 zip 檔。路徑省略 `slyguy.disney.plus/resources/lib/` |
| 預告 | 服務附在片子上的宣傳影片。Netflix 的種類是 `supplemental`，Disney+ 的頁面動作是 `trailer` |
| 自動預告 | 網頁版在展開卡片、詳細頁、首頁主打區自動播放的預告（UX-OBS-1 A4、A1、A5） |
| T-n | 第 7 節觀察清單的項目 |

## 總表

| # | 問題 | 結論 |
|---|---|---|
| 1 | 格式 | 2 個服務的預告都走正片的播放 API。Netflix：MSL `licensedManifest`，DASH。Disney+：`mediaPayload`，HLS（fMP4）。解析度與編碼 **[待觀察]** |
| 2 | 加密 | Netflix：網頁版播自動預告時有 license 請求，推定有加密 **[待觀察]**。附加元件的註解寫預告沒有 license，和網頁版的觀察不一致。Disney+：SG 用 Widevine 播預告，推定有加密 **[不確定]** |
| 3 | license | 有加密就要 license。是否占播放名額 **[不確定]**。依 REQ-UX-009，要 license 或占名額時不做自動預告 |
| 4 | 資料來源 | Netflix：Falcor `promoVideo`，加在現有的詳細頁請求，0 個新請求。Disney+：`getPage` 的 `trailer` 動作，0 個新請求 |
| 5 | 實作範圍 | 有加密：多 1 個播放引擎、租約與 license 的管理，約 4～6 個檔，2～3 個任務。沒有加密：還要新做 libav 的影片路徑 |
| 6 | 建議 | 自動預告現在不做。先做 qa 觀察（T-1～T-5）。可以先做「詳細頁的預告按鈕」：使用者按下才播，走現有的播放流程 |

---

## 1. 格式

**結論：** 2 個服務的預告都是一般的可播放項目，走和正片相同的播放 API。

### Netflix

| 項目 | 內容 | 來源 |
|---|---|---|
| 播放 API | 和正片相同的 MSL manifest 請求。`viewableId` 送預告的 id | `docs/player/msl.md` 第 11 節（第 728 行）：「預告片送 supplemental id」 |
| 附加元件的做法 | 預告的網址是 `supplemental/<id>`，用播放正片的同一個流程 | 附加元件 `utils/api_paths.py:115`、`:127-128` |
| 網頁版 | 播自動預告時有 `licensedmanifest` 請求 | obs 第 166 行、`handoff/NETFLIX-SESSION.md` 第 283 行 |
| 串流格式 | DASH。omniplay 的 manifest 請求只收 H.264 與 VP9 的設定檔 | `src/msl.rs:465-518` |
| 解析度、編碼 | **[待觀察]**（T-1）。manifest 的 `video_tracks[0].streams[].res_h` 與 `content_profile` | — |

- omniplay 的 manifest 請求寫死 `"isUIAutoPlay": false`（`src/msl.rs:501`）。附加元件也是 `False`（`services/nfsession/msl/msl_handler.py:218`）。網頁版播自動預告時送的值 **[待觀察]**（T-1）。
- manifest 請求的內容是 MSL 加密。qa 沒有讀到內容（obs 第 110 行）。所以預告的 manifest 欄位只能從網頁版的開發者工具觀察。

### Disney+

| 項目 | 內容 | 來源 |
|---|---|---|
| 預告的動作 | `getPage` 回應的 `actions[]` 中 `type` 是 `trailer` 的項目 | SG `plugin.py:204-205` |
| 播放 API | 用 `trailer` 動作的 `resourceId` 呼叫正片的播放 API（`mediaPayload`） | SG `plugin.py:584-585` |
| 串流格式 | HLS 主播放清單，`stream.sources[0].complete.url` | SG `plugin.py:585` |
| 分段 | 正片是 fMP4（`docs/disney/research.md` 2.2 節）。預告推定相同 **[不確定]** | — |
| 解析度、編碼 | **[待觀察]**（T-4） | — |

## 2. 加密

**結論：** Netflix 推定有加密 **[待觀察]**。Disney+ 推定有加密 **[不確定]**。只要有 1 個加密訊號，影片就只能走 CDM `DecryptAndDecodeFrame`（AGENTS.md 硬界線）。

### Netflix 的證據

| 證據 | 方向 | 來源 |
|---|---|---|
| 首頁主打區與詳細頁的預告自動播放時，有 `licensedmanifest`。詳細頁另有 `pbo_licenses` | 有加密 | obs 第 166 行 |
| 只看首頁與詳細視窗時，網頁版送 license 請求。hover 階段 11 次 | 有加密 | UX-OBS-1 第 76 行 |
| 附加元件釋放 license 的註解：「supplemental 種類沒有 license」 | 沒有加密 | 附加元件 `services/nfsession/msl/msl_handler.py:404-405` |
| 附加元件依 `video_tracks[0].hasDrmStreams` 決定加不加 `ContentProtection` | 2 種都支援 | 附加元件 `services/nfsession/msl/converter.py:85-86` |

- 網頁版的 license 請求不一定是預告的。網頁版可能為詳細頁的正片預先取 license。觀察紀錄沒有比對 license 請求與 manifest 的 `viewableId`。**[待觀察]**（T-1、T-2）
- 附加元件的註解只說明它自己的情況，沒有日期。**[不確定]**

### Disney+ 的證據

- SG 播預告時設定 Widevine 與 license 網址（SG `plugin.py:575-583`）。這只表示 SG 準備好處理加密，不證明預告有加密。**[不確定]**
- 正片的播放清單用 `METHOD=SAMPLE-AES-CTR`（`docs/disney/research.md` 2.2 節）。預告的 `#EXT-X-KEY` **[待觀察]**（T-4）。

### 對 omniplay 的影響

- 有加密：影片走 `DecryptAndDecodeFrame`，音訊走 CDM `Decrypt`。這是現有的路徑（`src/engine.rs:11-13`）。
- 沒有加密：可以用 libav 解碼（lead 決定 59 補充 3、4）。但現在的播放引擎沒有不加密的影片路徑。Disney+ 遇到沒有加密的片子直接停止（`src/disney_play.rs:1491-1493`）。libav 的 H.264 解碼器只用在 `bench`（`src/bench.rs:70-71`、`src/ffdec.rs`）。
- 不可行的做法：
  - 預告加密時，改找不加密或較低保護的串流。不可行，理由是 lead 決定 54。
  - 宣稱不同的裝置或安全等級，以取得沒有加密的預告。不可行，理由是 lead 決定 56 與 REQ-XPL-025。

## 3. license 與播放名額

**結論：** 預告有加密時要 license。是否占播放名額 **[不確定]**。依 REQ-UX-009，2 種情況都不做自動預告。

| 問題 | 結論 | 來源 |
|---|---|---|
| 要不要 license 請求 | 有加密就要。omniplay 的 Netflix 流程一律是 challenge、manifest、license（`src/netflix.rs:241-253`） | 程式碼 |
| 是否和正片共用名額 | **[不確定]**。Netflix 的名額以 license 計算（`docs/player/plan.md` 第 31 行）。預告的 license 是否算進名額，沒有公開資料 | T-5 |
| 要不要釋放 | 要。omniplay 的規則是取得 license 後一定釋放（REQ-PLAY-090、091）。附加元件的預告沒有可以釋放的 license（`msl_handler.py:404-405`） | 程式碼、附加元件 |
| 要不要租約 | 要。只要有 license 請求，就照 `handoff/NETFLIX-SESSION.md` 申請租約。lead 已規定在網頁版看首頁與詳細頁也要租約（第 283 行） | `handoff/NETFLIX-SESSION.md` |
| Disney+ 的名額 | **[不確定]**。SG 沒有 release 請求。名額可能用播放工作階段的心跳計算（`docs/disney/research.md` 4.3 節）。預告也建立播放工作階段（`mediaPayload`） | T-4 |

E123 的風險：

1. 停在卡片上就取 license。快速移過多張卡片時，license 請求的數量和卡片數相同。網頁版 hover 階段送了 11 次（UX-OBS-1 第 76 行）。
2. 預告的 license 沒有釋放時，會占住名額。使用者接著播正片時，可能出現 E123。
3. 使用者在選片畫面時，租約的持有者是 USER-BROWSE（REQ-MSV-032）。自動預告和正片同時存在時，同一個程序會有 2 個 license。這違反「任何時候最多只有 1 個 license」（REQ-UX-070）。
4. `nfplay probe` 只取 manifest，不取 license，不占名額（`handoff/NETFLIX-SESSION.md` 第 11 行）。預告如果沒有加密，manifest 的請求本身不占名額。這要用 T-1 確認。

## 4. 資料來源

**結論：** 2 個服務都能從現有的詳細頁請求取得預告的 id。開詳細頁不用多送請求。播放預告時，多送 1 次播放 API 的請求（Netflix：manifest，有加密時再加 license 與 release。Disney+：`getDeeplink` 不用，直接 `mediaPayload`，有加密時再加 license）。

### Netflix

| 來源 | 欄位 | 請求數 | 來源 |
|---|---|---|---|
| Falcor `videos.<id>.promoVideo` | `promoVideo.value.id` | 0（加在 `Catalog::details` 的欄位清單） | 附加元件 `utils/api_paths.py:54`、`:115`。omniplay `src/catalog.rs:656-659` |
| Falcor `videos.<id>.trailers` | 預告清單，最多 36 個 | 1 | 附加元件 `services/nfsession/directorybuilder/dir_path_requests.py:223-232`、`utils/api_paths.py:83-86`、`:96` |
| GraphQL `DetailModal` | 變數 `promoVideoId` | 網頁版用。omniplay 沒有這個請求 | obs 第 68 行 |
| GraphQL `DetailModalTrailers` | 變數 `videoIds` | 網頁版用。omniplay 沒有這個請求 | obs 第 66 行 |

- omniplay 已經有 `Kind::Supplemental`（`src/catalog.rs:62`、`:73`）。
- 附加元件寫：2022-10 起，預告清單的項目回傳 `movie` 種類，不是 `supplemental`（`services/nfsession/directorybuilder/dir_builder_items.py:297-300`）。所以不能用種類判斷是不是預告。
- 展開卡片的預告：網頁版從哪個請求取得 id **[待觀察]**（T-1）。首頁的排是 pinot GraphQL（`docs/ux-flow/research-nav.md` 第 0 節）。

### Disney+

- 詳細頁已經呼叫 `getPage`（`src/disney_catalog.rs:634-635`）。同一個回應的 `actions[]` 有 `trailer` 動作（SG `plugin.py:204-205`）。
- 播放正片時，`deeplink_id` 也讀 `getPage` 的 `actions[]`，略過 `trailer`（`src/disney_play.rs:663-690`）。測試用的假資料有 `trailer` 動作（`src/disney_play.rs:1777`），但這是測試資料，不是觀察結果。
- 卡片（排的項目）有沒有 `trailer` 動作 **[待觀察]**（T-4）。

## 5. 實作範圍

**結論：** 有加密時，約 4～6 個檔，2～3 個任務。沒有加密時，再加 1 個任務做 libav 的影片路徑。

### 要做的部分

| 部分 | 內容 | 檔案（推估） |
|---|---|---|
| 資料 | Netflix 的詳細頁請求加 `promoVideo`。Disney+ 解析 `trailer` 動作的 `resourceId` | `src/catalog.rs`、`src/disney_catalog.rs`、`src/catalog.rs` 的 `Details` 加 1 個欄位 |
| 播放引擎 | 用現有的 `Engine::start` 開第 2 個引擎。影片畫在卡片或詳細頁的區域。`video_out` 已經可以畫在任意的方框（`src/video_out.rs:3-5`） | 新增 `src/browse_trailer.rs` |
| 靜音 | 預設音量 0，按鈕切換。`Pcm` 已有 `volume`（`src/audio.rs:264`）。靜音時音訊仍要解碼，以保持音訊時鐘（`src/engine.rs:24-27`） | `src/browse_trailer.rs` |
| 開始條件 | 停在卡片上 0.4 秒後展開（REQ-UX-004），再開始播放。網頁版展開 450 ms 後播放（UX-OBS-1 A4） | `src/browse.rs`、`src/browse_home.rs` |
| 停止條件 | 滑鼠離開、開詳細頁、按播放、捲動、換頁、視窗失去焦點。停止後先釋放 license，再釋放解碼器（REQ-UX-009 的最低條件：1 秒內） | `src/browse.rs` |
| license | 正片開始前，一定先停止預告並釋放 license。任何時候最多 1 個 license（REQ-UX-070） | `src/browse.rs` |
| 名額錯誤 | 預告取得 license 失敗或 E123 時，不顯示錯誤，只顯示圖片。之後同一個程序不再播預告 | `src/browse_trailer.rs` |
| 沒有加密時 | 引擎加 libav 的影片路徑，只在沒有任何加密訊號時使用（lead 決定 59） | `src/engine.rs`、`src/ffdec.rs` |
| 測試 | 假資料加預告的 id 與 manifest，`NFVIEW_UI_SCRIPT` 操作 hover | `tests/fixtures/browse/` |

### GPU 與 CPU

- 正片 1080p 播放：`cpu_avg` 20.8%～28.0%，`pss_avg` 221～336 MiB（`docs/perf/memory.md` 9.2 節與第 75-78 行）。CPU 以單核 = 100% 計。
- 預告和選片畫面同時執行。選片畫面本身也在重畫。總負擔 **[不確定]**，要量測。
- 減少負擔的做法：預告限制在 540p 或 720p（`nfsource` 已有 `max_height`，`src/nfsource.rs:167`），同一時間只播 1 部預告。
- CDM 在 L3 用軟體解碼。快速移過多張卡片時，每張都要建立 CDM 工作階段、取 license、下載第 1 個分段。開始的延遲 **[不確定]**。

### 工作量（粗估）

| 任務 | 內容 | 條件 |
|---|---|---|
| 1 | 資料：預告的 id | 都要 |
| 2 | 詳細頁的預告（開始、停止、靜音、license 的順序） | 都要 |
| 3 | 展開卡片的預告（hover 的開始與停止、快速移動） | 都要 |
| 4 | 引擎的 libav 影片路徑 | 只在預告沒有加密時 |

## 6. 建議

**結論：** 自動預告現在不做。先做 qa 觀察。可以先做「詳細頁的預告按鈕」。

### 判斷

1. REQ-UX-009 規定：研究判定預告要 license 或會占播放名額時，不做。現有的證據指向「要 license」（第 2 節）。
2. 自動預告在使用者沒有按播放時取 license。每次 hover 都可能占名額。這和租約的規則（同一時間 1 個）衝突。
3. 預告如果沒有加密（T-1 確認），自動預告可行。但要先做任務 4（libav 的影片路徑），這是播放引擎的改動。

### 順序

| 順序 | 做什麼 | 條件 |
|---|---|---|
| 1 | qa 觀察 T-1～T-5 | lead 安排，要 Netflix 租約 |
| 2 | 詳細頁的預告按鈕：使用者按下後，用現有的播放流程播預告（租約、license、release 與正片相同） | 使用者按了才播，和按播放相同。需要 sa 新增需求，pm 排序 |
| 3 | 預告沒有加密時：自動預告，先做詳細頁，再做展開卡片 | T-1、T-2 證明沒有加密，而且 manifest 不占名額 |
| 4 | 預告有加密時：自動預告不做 | REQ-UX-009 |

- 順序 2 的網頁版依據：詳細視窗有「預告片和更多」區塊（UX-OBS-1 B6、B7）。附加元件也有手動播預告的功能（`navigation/actions.py:133-150`）。
- 順序 2 不占用額外的名額：預告和正片一樣由使用者開始，同一時間只播 1 個。

### 風險

| 風險 | 影響 | 做法 |
|---|---|---|
| 預告的 license 沒有釋放 | E123，使用者無法播正片 | 預告停止時一定 release。測試比照 REQ-PLAY-090 |
| 預告的 license 算進名額 | 和其他裝置的播放互相影響 | 自動預告不做（REQ-UX-009） |
| 快速 hover 送大量請求 | 服務可能限制請求頻率 **[不確定]** | 停留 0.4 秒後才開始。同一時間最多 1 部預告 |
| 預告和正片同時有 license | 違反 REQ-UX-070 | 正片開始前先停止預告 |
| 第 2 個引擎的 CPU 與記憶體 | 選片畫面變慢 | 限制解析度。量測後再定上限 |
| 附加元件的資料過期 | `promoVideo` 欄位可能已經不能用 | T-2 確認 |

## 7. 觀察清單（交 lead 安排 qa）

自動預告會取得 license（obs 第 166 行）。所以每一項都先向 lead 申請 Netflix 租約，做完歸還。只記錄欄位名稱、數量、種類與 id，不記錄帳號資料。

| 項目 | 服務 | 操作 | 要記錄的內容 |
|---|---|---|---|
| T-1 | Netflix | 滑鼠停在一般排的 1 張卡片，等預告播放 10 秒，移開 | (1) 預告開始前的 GraphQL 或 Falcor 請求中，預告 id 的欄位名稱。(2) `licensedmanifest` 的次數。(3) license 請求（`/license`、`pbo_licenses`）的次數與時間點。(4) 移開後 10 秒內有沒有 release 請求。(5) `<video>` 的解析度（`videoWidth`、`videoHeight`）。(6) 開發者工具的「Media」面板：編碼、是否有加密（`encrypted` 事件、`MediaKeys`） |
| T-2 | Netflix | 開 1 部電影的詳細視窗，預告播放 10 秒後關閉 | 和 T-1 相同。另記錄：`DetailModal` 的 `promoVideoId` 值是否和播放的 `<video>` 來源對應。license 請求是預告的，還是正片的（比對時間點與詳細頁的 id） |
| T-3 | Netflix | 在詳細視窗的「預告片和更多」區塊，點 1 個預告 | 網址的 id、`<video>` 是否有加密、播放時有沒有 license 請求 |
| T-4 | Disney+ | 停在 1 張卡片 10 秒，再開 1 部片的詳細頁 10 秒 | 網頁版是否自動播預告。`getPage` 回應的 `actions[].type` 清單。`mediaPayload` 的次數。播放清單的 `#EXT-X-KEY` 的 `METHOD`。license 請求的次數 |
| T-5 | Netflix | **需要 lead 判斷能不能做**：在名額已滿時，打開詳細視窗 | 預告是否播放，是否出現名額的錯誤。這一項要占滿名額，可能要 2 路租約（REQ-MSV-032）。lead 判斷不能做時，本項保持 **[不確定]** |

- T-1～T-3 的結果決定第 2 節與第 3 節的結論。
- T-4 的結果決定 Disney+ 的部分。
- 觀察結果回來前，本文件的 **[待觀察]** 不改。sa 依觀察修改 REQ-UX-009。
