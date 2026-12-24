# DEF-DSN-NOPLAYBACK：重新登入後播 Disney+ 回「這個片名沒有播放動作」（triage）

lead 決定 181 的回覆第 3 點。程式以 main c08319d8 為準。

## 結論

- 根因 [推論，證據見第 2 節]：登入資料檔在 browse 執行中換成新的登入，新 token 的設定檔不是 #2。browse 沒有發現設定檔改變。
  - browse 仍然以為 #2 是目前的設定檔，畫面上是 #2 的「繼續觀看」列。
  - 播放用登入資料檔中的 token，也就是新設定檔的 token。在這個設定檔下，`getPage` 的回應沒有 `playback` 動作，所以回 `NoPlayback`。
- lead 問的 3 件事：
  1. 設定檔：有關，這是主因。
  2. 卡片的資料：無關。同一個 id 的卡片詳細資料讀取成功。
  3. 重新登入後狀態沒有更新：有關。browse 沒有重新確認設定檔，M5 的重新登入流程也沒有。
- 「為什麼在新設定檔下沒有 `playback` 動作」無法從 log 確定。可能是新設定檔有年齡限制，或 token 沒有選設定檔。log 沒有記錄動作的種類。

## 1. 使用者的 log

只記結構。時間是 browse 的 t（秒）。

| t | log | 說明 |
|---|---|---|
| 1.619 | `profile service=disney remembered #2` | 啟動時記住的設定檔是 #2 |
| 1.624 | `[disney] profile #2: already current, no request` | 舊 token 的設定檔就是 #2，沒有切換 |
| 3.976 | `progress row=1 col=0 ... pct=29.3`、`row=1 col=1 ... pct=0.8` | 2 部片在 Disney+ 第 2 列（繼續觀看），各有書籤 |
| 30597 到 30725 | `card details login expired` 4 次 | 登入已失效（`docs/triage/RELOGIN-181.md`） |
| 30725 到 30919 | （沒有 log） | 登入資料檔在這段時間換成新的登入（約 09:28 到 09:31） |
| 30919.847 | `card details ready service=disney ... maturity=yes` | 新 token 可以用 |
| 30922.671 | `card play ... kind=movie`，`play direct load` | 從卡片直接播放 |
| 30922.683 | `[browse] service=disney account ready` | 播放用的帳號物件第 1 次建立 |
| 30923.700 | `[play] NoPlayback`，`play error ... (這個片名沒有播放動作。)` | 第 1 部失敗 |
| 30927.961 | 同上 | 第 2 部失敗 |

- 2 部片都是電影，都在 #2 的「繼續觀看」列。
- 這 2 個 id 的卡片詳細資料在 30921、30926 讀取成功，`maturity=yes`。卡片詳細資料也用 `getPage`。所以 id 是有效的頁面，卡片資料不是原因。

## 2. 新 token 的設定檔不是 #2 的證據

qa 的 log（ep/u2，09:35 啟動，登入恢復後第 1 次）：

```
[browse] t=0.756 profile service=disney remembered #2
[disney] profile #2: switch failed: ... switchProfile: error account.profile.pin.missing
[browse] t=1.010 profile service=disney #2 not switched (...): menu
...
[disney] profile #3: switched
[browse] t=9.365 profile service=disney remembered in services.json
```

- `DisneyCatalog::switch_profile`（`src/disney_catalog.rs` 844-870）只在 token 的設定檔不是目標時，才送 `switchProfile`。
- 09:35 送了 `switchProfile`，表示當時 token 的設定檔不是 #2。#2 有 PIN，所以回 `pin.missing`。
- 09:31 到 09:35 之間，沒有其他程序切換設定檔。所以使用者在 09:31 播放時，token 的設定檔也不是 #2。
- 注意：qa 在 09:35 改選 #3，並寫進 `services.json`。現在記住的設定檔是 #3，不是 #2。

## 3. 程式的位置

| 位置 | 行為 |
|---|---|
| `src/disney_catalog.rs` 123-170 `LoginToken` | 每個請求都重讀登入資料檔。檔案換了，下一個請求就用新 token，程式不知道檔案換過 |
| `src/disney_catalog.rs` 821-842 `profiles`、844-870 `switch_profile` | 目前的設定檔記在 `profile_state().active`。只有列出設定檔與切換時才更新 |
| `src/bin/omniplay/commands/browse.rs` 332-360 `DisneyLazy` | `reload` 只在 M5 的重新登入畫面確認成功後呼叫 |
| `src/browse_profile.rs` | 沒有任何和重新登入有關的處理（`rg relogin` 0 筆）。啟動時的設定檔流程（`listed`、`switched`）不會再執行 |
| `src/disney_play.rs` 648-662 `me` | 讀到 `activeProfile.id`，但沒有和 browse 的設定檔比對，也沒有寫進 log |
| `src/disney_play.rs` 689 `deeplink_id` | 頁面沒有 `playback` 也沒有 `playbackDeeplink` 動作時回 `NoPlayback`。log 沒有動作的種類 |

M5 的重新登入畫面也有同樣的問題：`relogin_done`（`src/browse.rs` 2956 起）重新載入首頁，但不重新選設定檔。首頁和播放都會用新 token 的設定檔，畫面上的設定檔名稱卻不變。

## 4. 修正方向

Scope：`src/browse.rs`、`src/browse_profile.rs`、`src/bin/omniplay/commands/browse.rs`、`src/disney_play.rs`（含測試）。

1. **發現登入換過，就重新選設定檔。**
   - 其他程序換掉登入資料檔時，`DisneyLazy` 要重新建立目錄。判斷方法：檔案的修改時間改變，而且不是本程序寫的（換新、切換設定檔、播放都會寫檔）。
   - 重新登入成功（M5 畫面，或上面的檢查）後，對該服務重新執行啟動時的設定檔流程。可以沿用 `Profiles::add`（`src/browse_profile.rs` 509）。
   - 記住的設定檔有 PIN 時，照啟動時的做法開 PIN 畫面。
   - 設定檔確定後，再重新載入首頁。
   - log：`profile service=disney relogin: recheck`。
2. **播放前比對設定檔。**
   - `me()` 的 `activeProfile.id` 和 browse 目前的設定檔不同時，不送 `getPage`，回新的錯誤「設定檔已改變，請重新選擇設定檔。」。
   - log 只寫編號，例如 `[disney] play profile token=#3 browse=#2`。不寫 id。
3. **`NoPlayback` 的 log 加動作種類。** 用現有的 `disney_catalog::action_types`（`src/disney_catalog.rs` 963），例如 `[disney] getPage no playback action types=trailer,modifySaves`。只有種類名稱，沒有 id。

## 5. 驗收

1. 單元測試（假的來源）：
   - 執行中換掉登入資料檔（新 token 的設定檔不同）：下一個請求之前，重新列出設定檔，並切回記住的設定檔。
   - 記住的設定檔有 PIN：開 PIN 畫面，不播放。
   - M5 重新登入成功後，同樣重新選設定檔。
   - 播放時 token 的設定檔和 browse 不同：回「設定檔已改變」，沒有 `getPage` 請求。
   - `NoPlayback` 的 log 有 `types=`，用假的 id 搜尋 log，0 筆。
2. qa 實測（Disney+ 帳號）：
   - browse 選設定檔 A，從「繼續觀看」播 1 部片，確認可以播。結束播放。
   - 不結束 browse。另開 1 個 omniplay 程序，把設定檔切到 B。
   - 回到 browse，再播同一部片。預期：browse 先重新選回 A（有 PIN 時要求 PIN），之後可以播。不出現「這個片名沒有播放動作」。

## 6. 查法與限制

- 只讀 log 與程式碼。log 讀取時過濾 `eyJ|Bearer|hmac=|psid=|aid=|did=`。
- 沒有讀登入資料檔，沒有送請求，沒有讀 pane。
- 設定檔只記編號，片名與 id 不寫進本文件。
