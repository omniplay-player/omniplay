# DEF-DSN-SHOWKIND：Disney+ 影集「暴君」判成電影，沒有選集

triage，2026-12-16。版本 c77e354。`src/browse.rs` 與 `src/disney_catalog.rs` 在 c77e354 與目前的 main 相同（`git diff --stat c77e354 HEAD` 沒有輸出），所以行號兩版通用。

## 1. 結論

根因已確定：詳細頁的「影集或電影」只看首頁卡片判斷的種類，不看詳細資料判斷的種類。這張卡片判成電影，所以詳細頁沒有選集，播放也走電影的路徑。lead 的推論正確。

| 項目 | 狀態 |
|---|---|
| 「暴君」是 `entity-3f1e307c-1868-4255-980b-ce28b60167f8` | 確定。使用者給的網址是 `/browse/entity-3f1e307c-…` |
| 詳細資料判成影集 | 確定（2.1 節） |
| 詳細頁只用卡片的種類 | 確定（2.2 節） |
| 這張卡片的 `metastringParts` 有 `runtime` | 確定。卡片判成電影只有這個條件（2.3 節） |
| 為什麼影集的卡片有 `runtime` | [不確定]。要用帳號觀察（第 5 節） |

## 2. 證據

### 2.1 詳細資料判成影集

- 截圖的詳細頁顯示「15+ · 1 季」。
- 「N 季」只在 `Details.season_count` 有值時才顯示（`src/browse.rs` 3632 到 3633 行）。
- `season_count` 只在 `page_kind(&page) == Kind::Show` 時有值（`src/disney_catalog.rs` 597、609 行）。
- `page_kind` 判成影集的條件是：頁面有 `type == "episodes"` 的 container（781 到 789 行）。
- 所以這部片的 `getPage` 有 `episodes` container。詳細資料的判斷正確。交接單第 1 點的候選（頁面沒有 `episodes` container）排除。

### 2.2 詳細頁只用卡片的種類

- `open_details`（`src/browse.rs` 1893 行）用卡片的 `TitleRef.kind` 決定 `show`。只有 `show` 才送 `Job::Seasons`（1919 到 1921 行），log 的 `kind=` 也是這個值（1916 行）。
- `details_done`（1534 行）只存 `d.data`，不改 `d.item.kind`。
- 下面 3 處都看 `d.item.kind`：
  - `draw_details`（3641 行）：不是影集就畫「播放」按鈕後結束，不畫季與集。
  - `play_if_waiting`（1470 行）：重新登入後播放的條件。
  - `request_play`（1777 行）：不是影集就用片名 id 播放，不選集。
- log 印出 `page=details open id=entity-3f1e307c-… kind=movie`，之後沒有 `seasons count=`。這和上面的程式一致。

### 2.3 卡片判成電影的條件

`title_ref`（`src/disney_catalog.rs` 831 行）依序判斷：

1. `visuals.episodeTitle` 存在：集。
2. `metastringParts` 有 `runtime`：電影。
3. `metastringParts` 不是空的：影集。
4. 其他：不明。

這部片判成電影，所以卡片沒有 `episodeTitle`，但 `metastringParts` 有 `runtime`。SG 的 `_parse_row` 用同樣的規則（`dsn/plugin.py` 541 到 553 行），所以 SG 也會把這張卡片判成電影。SG 不能當作卡片判斷的依據。

### 2.4 播放的結果也符合

- 使用者用電影的路徑播放片名 id。服務用 deeplink 把影集片名轉成 1 集（第 1 集或繼續觀看的集）。
- 那次的播放清單是 4061 秒，是 1 集的長度，不是整季。

## 3. 修正方式

### 3.1 詳細資料回來後，以它的種類為準（主修正，`src/browse.rs`）

在 `details_done` 的 `Ok(x)` 分支：

1. `x.kind` 是 `Unknown`，或和 `d.item.kind` 相同：不做事。
2. `x.kind` 是 `Show`，`d.item.kind` 不是：
   - 設定 `d.item.kind = Kind::Show`。
   - 設定 `d.seasons_load = Some(Load::Loading)`。
   - 送 `Job::Seasons(d.key.clone())`。Disney+ 的 `getPage` 保留 30 秒（`PAGE_TTL`），所以不會多 1 個請求。
3. `x.kind` 是 `Movie`，`d.item.kind` 是 `Show`：
   - 設定 `d.item.kind = Kind::Movie`。
   - 清除 `seasons` 與 `episodes`，設定 `seasons_load = None`、`ep_load = None`。
4. 種類改變時印 1 行：`page=details kind=show (card=movie) id=<id>`。
5. 最後照現在的順序呼叫 `play_if_waiting`。

注意：

- `Job::Seasons` 用現有的世代檢查（`Slot::Details`，`src/browse.rs` 713 行）。使用者在詳細資料回來前離開詳細頁時，舊的回覆不改新的頁面。
- 首頁卡片的種類不改。卡片的判斷由 3.2 節處理。
- Netflix 的詳細資料與卡片的種類來自同一個 `summary.type`（`src/catalog.rs` 1062 行）。兩者相同時不做事，所以 Netflix 的行為不變。

### 3.2 卡片的判斷（次要，`src/disney_catalog.rs` `title_ref`）

- 有帳號觀察的結果（第 5 節）之前，不改 `title_ref`。3.1 節修正後，卡片判錯只影響詳細資料回來之前的畫面（約 0.3 秒）。
- 觀察結果顯示影集的卡片有固定的欄位（例如季數）時，再加規則：有這個欄位就判成影集，優先於 `runtime`。

## 4. 測試案例

`src/browse.rs` 的 `Model` 測試，用現有的假 `Source`：

| 編號 | 情況 | 預期 |
|---|---|---|
| T1 | Disney+ 卡片 `Movie`，詳細資料 `Show`（2 季） | `d.item.kind == Show`。`out` 有 `Job::Seasons`。`seasons count=2`。`request_play(None)` 播第 1 季第 1 集的 id，不是片名 id。log 有 `kind=show (card=movie)` |
| T2 | 卡片 `Show`，詳細資料 `Movie` | `d.item.kind == Movie`。`seasons` 與 `episodes` 是空的。`request_play(None)` 播片名 id |
| T3 | 卡片 `Movie`，詳細資料 `Unknown` | 種類不變，不送 `Job::Seasons` |
| T4 | 卡片 `Movie`，詳細資料 `Show`，回覆前先按返回再開另一部片 | 舊的回覆不改新的詳細頁，不送 `Job::Seasons` |
| T5 | 重新登入流程（`relogin_flow` 的寫法），卡片 `Movie`，詳細資料 `Show` | `play_if_waiting` 等集清單好了才播，播的是集的 id |
| T6 | Netflix：電影與影集各 1 部，卡片與詳細資料種類相同 | `out` 的工作與修正前相同（電影只有 `Details`，影集是 `Details` 與 `Seasons`）。沒有 `kind=… (card=…)` 的 log |

`src/disney_catalog.rs`：

| 編號 | 情況 | 預期 |
|---|---|---|
| T7 | `details` 讀 `page_series.json`，其中 `visuals.metastringParts` 加上 `runtime` | `kind == Show`，`season_count` 有值。`episodes` container 優先於 `runtime` |
| T8 | 第 5 節觀察後才加：影集卡片的 fixture（有 `runtime` 與觀察到的影集欄位） | `title_ref` 判成 `Show` |

## 5. 要用帳號觀察的項目（交 lead，qa 在 DSN-ACCT-1 做）

只記欄位名稱與型別，不記值、不記帳號資料。triage 不送 Disney+ 的請求。

1. 首頁或搜尋結果中「暴君」（`entity-3f1e307c-…`）的卡片：
   - 在哪一排（排的 `type` 與 `style.name`，不記排名）。
   - `visuals` 的欄位名稱。
   - `visuals.metastringParts` 的欄位名稱，與 `runtime` 底下的欄位名稱。
2. 同一排中另一部判成影集的片（例如 `entity-a553e245-…`）的卡片，記同樣的項目。比較 2 張卡片的欄位差異。
3. `entity-3f1e307c-…` 的 `getPage`：`containers` 的 `type` 清單，與 `visuals.metastringParts` 的欄位名稱。
