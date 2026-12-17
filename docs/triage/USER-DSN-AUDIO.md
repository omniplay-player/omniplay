# USER-DSN-AUDIO：Disney+ 的預設音軌選錯

- 日期：2026-12-17
- 交接單：`handoff/USER-DSN-AUDIO-triage.md`
- 範圍：讀程式、使用者執行中的 `omniplay-dev browse` 的 pane 輸出（照硬界線過濾）、公開的參考程式。沒有播放，沒有送 Disney+ 的請求。

## 1. 結論

- **根因是 (a)。** omniplay 照主播放清單的順序選音軌，第 1 條是英語。使用者要的很可能是韓語（原文）：開播後 36 秒，使用者從選單換成韓語。
- 程式照設計動作，不是 (b)。`select_with` 把 `DEFAULT=YES` 的語言排第 1，播放器播第 1 條（第 3 節）。
- omniplay 沒有用到下面 2 個值。網頁版選預設音軌很可能用其中之一。**[不確定]**
  - 設定檔的語言偏好（`attributes.languagePreferences`，`docs/disney/research.md` 497 行）。
  - 片子的原文語言（`playerExperience.originalLanguage`，SG 用它，第 4 節）。
- 要先由 qa 觀察網頁版的規則（第 5 節），sa 再補 REQ-DSN-017 的預設規則。

## 2. 第 1 項：使用者那次播放的 log

來源：pane `w1A:pBV`（`omniplay-dev browse`，執行檔 `6825803`，03:03 建置）。只取語言代碼與旗標。

- 片子：Disney+ 影集，第 1 季共 4 集，播第 1 集。
- `[hls] master` 行：
  - 12 個 variant。選到 `1280x720`、`avc1.64001f,mp4a.40.2`。
  - 音軌 6 條，順序 `en,fr-FR,de,ko,es-ES,th`。
  - 字幕 33 條，加密 `cenc`。
- 播放器從第 1 條（`en`）開始。選單顯示 `current English`。
- `[ui] t=51.689 audio track=Korean via=menu`：使用者自己換成韓語。
- **`DEFAULT=YES` 是哪一條：log 沒有記。** 推定是 `en`，或這個音訊群組沒有 `DEFAULT=YES`：
  - `ko` 排在第 4。`DEFAULT=YES` 在 `ko` 時，`select_with` 會把它排第 1。
  - 6 條的順序和英文名稱的字母順序相同（English、French、German、Korean、Spanish、Thai）。這像清單原本的順序，沒有重新排過。
  - `DEFAULT=YES` 只在別的 `AUDIO` 群組時，`select_with` 看不到它（只看選到的 variant 的群組）。這個情況沒有排除。**[不確定]**

## 3. 第 2 項：程式照 `DEFAULT` 選軌

- `src/hls.rs` 188 行：`DEFAULT=YES` 讀成 `Rendition.default`。
- `src/hls.rs` 558～563 行：選到的 variant 的 `AUDIO` 群組中，`default` 那條的語言排第 1，其他照清單順序。
- `src/disney_play.rs` 1496～1505 行：照這個順序建立 `audio`。
- `src/engine.rs` 800 行：播放器從 `audio[0]` 開始。
- 這些步驟和 log 一致。沒有找到程式的錯誤。

## 4. 參考：SG 的做法

SG（`docs/disney/research.md` 第 15 行的版本）：

- `slyguy.disney.plus` `plugin.py` 853 行：把 `playerExperience.originalLanguage` 交給共用模組。
- `script.module.slyguy` `resources/lib/proxy.py` 1144～1295 行：
  - 先把主播放清單的 `DEFAULT=YES` 記下來，再全部清掉。
  - 使用者在 SG 的設定中選預設語言。可以選 `default`（主播放清單的 `DEFAULT`）、`original`（`originalLanguage`）、`interface`（介面語言）或語言代碼。
  - 沒有設定時，用主播放清單的 `DEFAULT`。
- SG 另外提供 `original` 選項。這表示主播放清單的 `DEFAULT` 不一定是原文語言。
- SG 是 Kodi 的附加元件，不是網頁版。網頁版的規則要觀察。

## 5. 第 3 項：qa 觀察（O-AUD）

只記語言代碼、旗標、欄位名稱。不記 URL、token、設定檔 id、帳號識別碼。

### 5.1 不用播放

1. 網頁版的設定檔語言：`EntitledGraphMeQuery`（或網頁版讀設定檔的請求）回應中，目前設定檔的 `attributes.languagePreferences`。記每個 key 的名稱與值，例如 `appLanguage`、`playbackLanguage`、`subtitleLanguage`、`preferAudioDescription`、`preferSDH`。語言代碼是設定，不是識別碼。
2. 網頁版設定頁中，這個設定檔的「音訊語言」顯示什麼。
3. 使用者回報的影集：詳細頁的回應中，有沒有 `originalLanguage` 或其他原文語言的欄位。記欄位的路徑與值。

### 5.2 要播放（Disney+ 租約，每部播 10 秒以內）

4. 使用者回報的影集第 1 集：
   1. 網頁版開始時選到的音軌語言（播放器選單中選取的那一項）。
   2. 主播放清單每一條 `TYPE=AUDIO` 的 `GROUP-ID`、`LANGUAGE`、`NAME`、`DEFAULT`、`AUTOSELECT`、`CHANNELS`、`CHARACTERISTICS`。不記 `URI`。
   3. `playerExperience`（或同一類的回應）有沒有 `originalLanguage`，值是什麼。
   4. 播放請求（`playback`）本文中和語言有關的 key 名稱與值。
5. 另 1 部片，要有第 1 項的 `playbackLanguage` 那種語言的音軌，而且這個語言不是原文。例如有國語配音的動畫電影。記錄同第 4 項。這部用來判斷網頁版先用設定檔語言，還是先用原文語言。

### 5.3 判讀表

| 第 4 項選到的語言 | 第 5 項選到的語言 | 網頁版的規則 |
|---|---|---|
| 原文（`ko`） | `playbackLanguage` | 先用設定檔語言，沒有這個語言的音軌時用原文 |
| 原文 | 原文 | 一律用原文 |
| 和 `DEFAULT=YES` 相同 | 和 `DEFAULT=YES` 相同 | 照主播放清單（這時 omniplay 的群組處理要再查，第 2 節） |
| 其他 | 其他 | 回報 triage |

## 6. 修正方向（O-AUD 之後寫交接單）

- 音軌排序加 1 個「偏好語言清單」，依 5.3 節的規則產生。例如：設定檔的 `playbackLanguage`、原文語言、`DEFAULT=YES`、清單順序。
- 語言比對要處理地區碼，例如 `ko` 和 `ko-KR`、`zh-Hant` 和 `zh-TW`。比對規則照觀察到的代碼決定。
- 資料來源：
  - 設定檔語言：`Q_PROFILES`（`src/disney_catalog.rs` 79 行）現在沒有讀 `languagePreferences`。要在同一個請求加欄位，不新增請求種類。
  - 原文語言：看第 3、4.3 項在哪個 omniplay 已經送的回應中。
- REQ-DSN-017 的「同語言、同格式選加密的那條」不變。
- Scope 預計：`src/hls.rs`（`select_with` 的語言順序）、`src/disney_play.rs`、`src/disney_catalog.rs`。

## 7. 其他發現（不在本缺陷範圍）

- **進度回報 HTTP 400：** 這次的 log 有 `[disney] progress ... not sent (HTTP 400)`。使用者的執行檔是 03:03 建置的 `6825803`，在 DEF-DSN-PROGRESS-400 的修正合併（05:59）之前。換成新的執行檔後，預期不再出現。
- **`appLanguage`：** `Session.app_language`（`src/disney_catalog.rs` 255 行）只有測試會設定，程式沒有填入。所以目錄請求一律送 `DEFAULT_LANGUAGE`。**[不確定]** 這對目錄語言有沒有影響，要另外查。第 6 節讀 `languagePreferences` 時，可以一起填入。
