# 使用者需求：Disney+ 顯示看到哪一集與觀看進度（2026-12-18）

- 來源：使用者在唯讀查詢 session（netflix-linux-poc-1a）提出，經該 session 轉給 lead。
- 暫定任務 ID：**DSN-PROGRESS-READ**（pm 登錄時可改）。

## 現況（該 session 的唯讀查證，lead 確認方向）

- 送出進度已完成（D1-PLAY、DEF-DSN-PROGRESS-400）。
- 讀回進度沒有做：`src/disney_catalog.rs` 的詳細頁（`bookmark_s: None`、`current_episode: None`）、集清單（`bookmark_s: None`）、首頁卡片 `TitleRef`（`bookmark_s: None`）都沒有資料。
- 結果：播放鍵固定「播放 第 1 季第 1 集」，集清單沒有已看標示，「繼續觀看」排沒有進度條。
- UI 已共用，Netflix 正常（`browse_details.rs` 的選集邏輯、`catalog.rs` 的 `current_episode`）。只缺 Disney+ 的資料來源。
- 和 TD-DSN-PROGRESS-HB（送出的位置更準）不同件。

## lead 的判斷

- 可行性要先觀察：`docs/disney/research.md` 有 `getUpNext`（下一集），可以決定播哪一集。每集的 bookmark 位置在研究文件中沒有對應的端點。
- 前提：qa 用 Disney+ 網頁版（測試瀏覽器 9335）觀察詳細頁、集清單、「繼續觀看」卡片的進度從哪個回應來。只記端點名稱、欄位名稱與型別，不播放（或用 Disney+ 租約播 1 次讓進度產生）。pm 列進 `handoff/NF-OBS-NEXT-pm.md` 的 Disney+ 項目，和第 21 項同一次做。
- 只用網頁版本身會送的請求（決定 74）。開詳細頁不加新的請求種類為佳；要加時在派工前由 lead 決定。
- 觀察完成後 sa 寫 REQ，lead 派 swe（資料）。UI 已有，不需要 design。

## 建議的驗收（給 sa 參考）

1. 看過一部分的影集，詳細頁播放鍵顯示「繼續播放 第 X 季第 Y 集」，從 bookmark 開始。
2. 集清單顯示各集進度與已看。
3. 首頁「繼續觀看」卡片有進度條。
4. 和網頁版同一個設定檔比對一致。

版本與順序由 pm 定。

## 補充（使用者，2026-12-18）

- 使用者原話：「這2個都是可以跨平台同進度 一定都有 api 可以取得播放狀態」。
- **可行性不再是 [不確定]。** 觀察只用來找「哪個請求、哪個欄位」，不是判斷有沒有。網頁版詳細頁、集清單、「繼續觀看」卡片的進度條就是這份資料。
- **先查開源程式，再用帳號：** `docs/disney/research.md` 第 2 節列的開源參考（D0 用過的），先查有沒有讀回進度的端點與欄位（例如每集的播放位置、上次看的集），只讀程式，不送請求。這一步可以先做（swe 或 triage，研究文件），結果能縮小第 28 項觀察的範圍。
- **Netflix 不用改：** 讀回進度已經在用（`catalog.rs` 的 `bookmarkPosition`、`current_episode`）。
- **音軌（USER-AUDIO-DEFAULT）：** 觀察到服務端會跨裝置記住音軌的選擇（每部片或每個設定檔）時，照服務的資料選，和第 29、30 項一起判讀。
