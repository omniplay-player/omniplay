# APPLETV-PROGRESS 實測（qa）

- 對象：issue #1179，PR #1180（main 606e27e5）。
- 執行檔：606e27e5 的 release build（`git archive` 取出後建置）。
- release regress：platform-merge 回報 pass=16、diff=0、load_max=12.95，和 main 相同。
- 依據：pm `pm-1179-qa.md`，lead 補充 2 第 4 節第 3 點，REQ-ATV-030 (17)。Apple TV 租約是 lead 預先同意的 1 次。
- 播放用 `tools/headless.sh`，聲音送到 nfnull。

## 1. 結果

不通過。依條件停止，不重試，已回報 lead。

| 項目 | 結果 |
|---|---|
| `[appletv] progress sent` 那行的數字和 OBS3 相同 | 不通過：沒有這行。停止後是 `[appletv] progress failed status=nouser` |
| 網頁版「繼續觀看」的位置等於送出的 `play_head_ms` / 1000 | 沒有做：沒有送出觀看狀態 |
| license 已釋放 | 通過：`play end ... license released`，exit 0，沒有 E123 |

## 2. 步驟

- 租約：15:33 領，15:34 歸還。
- 用 browse 開 Apple TV「繼續觀看」列的第 1 個：外放特務組第 1 季第 4 集（`umc.cmc.3m94dlpwwzy1ttuzxb9smndkn`）。開始前先做 1 次不播放的 browse，確認這個位置是這集。
- t=22 開始播放，t=54 按 `Q` 停止。`shown=594 dropped=0`，span 25.28 s。

## 3. log 摘要

- 開始時沒有 `progress` 的 log。`player-tabs` 有沒有送出，log 看不出來。
- 停止時：`license released`，之後 `progress failed status=nouser`。
- `play end id=umc.cmc.3m94dlpwwzy1ttuzxb9smndkn via=Q license released`。

## 4. 原因（從程式看）

- `src/appletv_progress.rs` 第 17 行：`context.user.id` 只用登入資料中的 cookie `pldfltcid`。沒有這個 cookie 時，不送觀看狀態。
- `nouser` 表示 omniplay 的 Apple TV 登入資料沒有 `pldfltcid`。qa 沒有讀登入資料，只依程式與 log 判斷。
- `pldfltcid` 在 `COOKIE_NAMES` 裡已經存在，從 APPLETV-LOGIN（#1035）起就有。**[推論]** 存登入資料的那時候，瀏覽器還沒有這個 cookie。
- OBS2 在 9339 的 cookie 有找到 `pldfltcid`。那是 qa 用網頁版播放以後的狀態。

## 5. 下一步（lead 決定）

1. 重新存 Apple TV 的登入資料（lead 的 `login appletv`），讓資料有 `pldfltcid`，再實測 1 次。
2. 這次沒有送出觀看狀態，omniplay 沒有改帳號的位置。網頁版「繼續觀看」沒有看。
