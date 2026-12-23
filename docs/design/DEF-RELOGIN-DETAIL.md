# DEF-RELOGIN-DETAIL：詳細頁遇到登入失效時開重新登入畫面

需求：REQ-MSV-041、042。issue #502。

## 1. 問題

- 登入失效後，點開詳細頁，畫面顯示 `載入失敗：catalog: not logged in (run omniplay login netflix)`，只有「重試 (F5)」。
- 首頁的片子已經會開重新登入畫面。詳細頁、選集、搜尋沒有接上。

## 2. 觸發點

回覆是 `CatalogError::NotLoggedIn` 時，程式在收到回覆的同一幀開重新登入畫面（`Model::page_login_expired`）。Netflix 與 Disney+ 規則相同。

| 回覆 | 畫面開在哪裡 | 畫面開著時，該部分的狀態 |
|---|---|---|
| 詳細頁的 `details` | 詳細頁上 | 讀取中（不顯示錯誤） |
| 選集的 `seasons` | 詳細頁上 | 讀取中 |
| 集清單的 `episodes` | 詳細頁上 | 讀取中 |
| 搜尋 | 搜尋頁上 | 該服務的群組讀取中 |
| 卡片展開的 `details`（`CardDetails`） | 不開 | 卡片沒有分級與類型，同現有失敗 |

- 搜尋 2 個服務都失效時：畫面屬於先到的服務，後到的群組直接顯示失敗與「重試 (F5)」。
- 登入檢查成功時，清掉該服務失敗的卡片資料，卡片展開會重讀。
- 同一次開詳細頁常有 `details` 與 `seasons` 都失效。畫面已開著時，後到的回覆不再開第 2 個。
- 直接播放（`direct`，詳細頁不顯示）不開畫面，照舊顯示播放失敗。
- 其他錯誤（網路錯誤等）照舊：顯示「載入失敗」與「重試 (F5)」。

## 3. 卡片展開

- 卡片展開的讀取在背景，滑鼠經過就會送。這時開畫面會搶焦點，所以不開。
- 回覆 `NotLoggedIn` 時，卡片記成沒有資料，log 是 `card details login expired service=<服務> id=<id> (no screen)`。
- 使用者點卡片、開詳細頁時，詳細頁的 `details` 同樣回 `NotLoggedIn`，這時才開畫面。

## 4. 畫面關閉後回到哪裡

`Relogin.from` 記下畫面從哪裡開（`ReloginFrom`）。

| `from` | 取消（Esc、「取消」） | 檢查成功（登入檔更新或「重新檢查」） |
|---|---|---|
| `Home`（現有） | 關畫面，留在首頁 | 照現有 `Job::Relogin`：重讀首頁，有選片就開詳細頁播放 |
| `Details` | 關畫面，再 `back`：回到開詳細頁之前的畫面（首頁或頁面），焦點在原本的卡片 | 重新讀詳細頁：同 `load_details`，重送 `details`、`seasons`、`episodes` |
| `Search` | 關畫面，留在搜尋頁，該服務的群組顯示失敗與「重試 (F5)」 | 只重送該服務的搜尋，其他群組不動 |

- 檢查成功仍先走 `Job::Relogin`：重新載入登入資料，再讀首頁。首頁成功才算登入。這一步同時更新該服務的首頁分區。
- 登入檔 2 秒檢查、Esc、Enter、`Q` 的行為不變。

## 5. log

- `login expired service=<服務> part=<details|seasons|episodes|search>`
- `relogin open service=<服務> id=- from=<Home|Details|Search>`
- 取消：`relogin cancel service=<服務>`，詳細頁再有 `page=<home|search> back`。
- 檢查成功：`relogin ok service=<服務>`，接著 `relogin reload details service=<服務> id=<id>` 或 `relogin reload search service=<服務> term_len=<字數>`。

## 6. 驗證

單元測試（`src/browse.rs`），用 REQ-MSV-040 的注入方式：回覆 `NotLoggedIn` 的假目錄，Netflix 與 Disney+ 各一次。

- `relogin_on_details_and_seasons`：`details`+`seasons`、只有 `seasons`、只有 `details` 都開畫面，沒有「載入失敗」。檢查後回到同一部片的詳細頁，3 個部分都讀好。
- `relogin_on_details_cancel_goes_back`：取消後在首頁，詳細頁關閉，焦點不變。
- `relogin_on_search`：開畫面、檢查後重搜。取消後群組失敗。
- `card_details_not_logged_in_no_screen`：卡片展開不開畫面。開詳細頁才開。
- `details_other_error_keeps_retry`：網路錯誤照舊。
