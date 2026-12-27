# DEF-ATV-NOUSER：Apple TV 登入資料沒有 `pldfltcid`，觀看狀態不送出

來源：lead `wt/lead-build/lead-atv-nouser.md` 第 2 節。qa 紀錄是 `docs/qa/APPLETV-PROGRESS.md`。

程式以 main 73e57415 為準。只讀程式與 OBS 的紀錄。沒有用帳號，沒有播放，沒有讀登入資料。

## 1. 結論

- 根因未確定。程式這一側確定：omniplay 只在登入的那一刻讀 1 次 cookie，之後不再補。`pldfltcid` 那時不在時，之後永遠不會有（第 3 節）。
- 紀錄不夠的地方：`pldfltcid` 由誰設定、什麼時候出現，現有的 OBS 都沒有記（第 2 節）。
- 第 5 節列出要 qa 觀察的 3 項。結果決定修正的做法（第 6 節）。
- 屬於登入狀態（決定 259 第 2 項）。pm 標「需 lead」。

## 2. `pldfltcid` 什麼時候出現（第 2 節第 1 點）

| 紀錄 | 內容 | 說明 |
|---|---|---|
| `docs/qa/APPLETV-OBS4.md` 第 36 行 | 9339 的 cookie 有 `pltvcid` 與 `pldfltcid`，網域 `.tv.apple.com`、`.apps.apple.com`，182 天，長度 35 | 這是 T1（不播放）讀的。但 9339 的設定檔在 OBS4 之前就已登入，可能已經開過頁面。首頁也會自動播主打內容的預告（OBS4 第 0 節） |
| `docs/qa/APPLETV-OBS4.md` 第 47 行 | `tv.apple.com/api/uts/v3/...`、`amp-account.tv.apple.com`、`buy.tv.apple.com` 的請求帶這個 cookie | 只記了「帶」，沒有記「誰設定」 |
| `docs/qa/APPLETV-PROGRESS-OBS2.md` 第 80 行 | `context.user.id` 只和 cookie `pldfltcid` 的值相同。API 回應、JS 檔、儲存區都沒有 | 值不在回應的內文裡。是不是在某個回應的 `Set-Cookie` 裡，沒有查 |

| `docs/qa/APPLETV-LOGIN.md` 第 20、38 行 | omniplay 登入時 `[appletv] login ok names=5`。允許清單有 9 個名稱，缺 4 個。缺哪 4 個沒有記 | omniplay 的登入資料少了一部分名稱，有實際紀錄。缺的是不是 `pldfltcid`，紀錄沒有寫 |

- 3 份 OBS 紀錄都沒有記 `Set-Cookie` 的來源，也沒有記登入後第幾秒出現。
- 9339 是測試瀏覽器的設定檔，不是 omniplay 登入用的設定檔（`login_browser::profile_dir("appletv")`，`src/appletv_login.rs:217`）。9339 有這個 cookie，不代表 omniplay 的設定檔也有。
- `pltvcid` 與 `pldfltcid` 的網域、天數、長度都相同。[推論] 2 者由同 1 個地方同時設定。
- qa 的推論「網頁版播放後才出現」沒有紀錄支持，也沒有紀錄反駁。[待觀察]

## 3. omniplay 存 cookie 的時機（第 2 節第 2 點）

1. `omniplay login appletv` 開瀏覽器，馬上開始讀 cookie（`wait_login` 的 `first` 是 `Duration::ZERO`，`src/appletv_login.rs:249`）。
2. 每 2 s 讀 1 次（`POLL`，`src/appletv_login.rs:32`）。第 1 次讀到 `media-user-token`，而且帳號請求不是 401，就接受並存檔（`wait_inner`，`src/appletv_login.rs:202`、`src/appletv_login.rs:203`）。
3. 存的是那一刻允許清單裡有的名稱（`Cookies::from_pairs`，`src/appletv_login.rs:62`）。`pldfltcid` 在允許清單裡（`src/appletv_login.rs:29`）。
4. 之後不再讀。背景更新只在服務拒絕使用者 token 時執行，而且只接受新的 token（`Refresher::refresh`，`src/appletv_login.rs:282`）。
5. 所以：`pldfltcid` 在 `media-user-token` 之後才出現時，即使只晚 1 s，omniplay 的登入資料也永遠沒有它。

### 3.1 可能的原因（還沒分辨）

| 候選 | 內容 | 程式 |
|---|---|---|
| A. 時機 | 登入接受時，`pldfltcid` 還沒出現。之後才由網頁或服務設定 | 第 3 節第 1～5 點 |
| B. 讀取的範圍 | `read_cookies` 只問 `https://tv.apple.com/` 的 cookie。這個 cookie 的 path 不是 `/` 時，`Network.getCookies` 不回它 | `src/appletv_login.rs:175` |
| C. 值的過濾 | `from_pairs` 丟掉含可見 ASCII 以外字元的值 | `src/appletv_login.rs:64` |

- OBS4 只記了網域、天數、長度，沒有記 path，也沒有記值的字元種類。所以 B、C 都不能排除。
- 這 3 個候選和第 4 節的 `Set-Cookie` 是不同的問題。第 5 節的觀察可以一次分辨。

## 4. omniplay 收到的 `Set-Cookie`（第 2 節第 3 點）

1. 目錄的 `Session` 保留首頁 HTML 那些回應的 `Set-Cookie`（`src/appletv_catalog.rs:417` 到 `src/appletv_catalog.rs:424`）。
2. 播放時只從裡面取 `PLAYLIST_COOKIES` 的 4 個名稱（`src/appletv_play.rs:52`、`src/appletv_play.rs:255`）。沒有 `pldfltcid`。
3. 帳號請求（`Client::account`，`src/appletv_auth.rs:194`）不讀回應的 `Set-Cookie`。
4. 沒有任何 log 印 `Set-Cookie` 的名稱。所以這些回應有沒有 `pldfltcid`，現有的 log 看不出來。[待觀察]

## 5. 要 qa 觀察的項目（交 pm 開觀察任務）

用 1 個新的暫時瀏覽器設定檔，不用 9339 現有的設定檔。只記名稱、時間、網域與請求的主機與路徑，不記值。

1. 登入的過程：從開頁面起，每 1 s 讀 1 次 `Network.getCookies`。記下 `media-user-token`、`pltvcid`、`pldfltcid` 各在第幾秒出現。
   - 讀 2 種：不帶網址的全部 cookie，以及帶 `https://tv.apple.com/` 的（和 omniplay 相同）。2 者不同時，記下差的名稱（候選 B）。
   - 每個名稱記 path，以及值是否只有可見 ASCII（候選 C）。
2. 設定的來源：記下回應的 `Set-Cookie` 有 `pldfltcid` 的請求（主機與路徑）。整個過程都沒有時，再查 `document.cookie` 有沒有寫它（由 JS 設定）。
3. 沒有出現時，依序做下面的事，每做 1 件就讀 1 次：
   1. 開首頁，等 30 s。
   2. 開 1 部片的頁面。
   3. 播放 1 次（要 Apple TV 租約，lead 同意）。

## 6. 修正的方向（依第 5 節的結果）

| 結果 | 修正 |
|---|---|
| 登入後幾秒內就出現 | 登入時讀到 `media-user-token` 後，再等 `pldfltcid` 最多 N s（N 由觀察決定）。已經登入的使用者：在不送觀看狀態以前，用登入的設定檔以無頭方式讀 1 次 cookie，補上缺少的允許名稱。不改 token |
| 在 omniplay 自己會送的請求的 `Set-Cookie` 裡 | 從那個回應的 `Set-Cookie` 取值，只放在記憶體（lead 第 2 節第 3 點） |
| 只在網頁版播放之後出現 | omniplay 拿不到。不可以自己產生這個值（不偽造身分）。lead 決定是否接受「不送觀看狀態」 |
| path 不是 `/`（候選 B） | `read_cookies` 的網址改成能取到它的範圍，仍只留允許清單的名稱 |
| 值有其他字元（候選 C） | 照 cookie 的規則改 `from_pairs` 的值檢查。不放寬到控制字元 |

- 3 種都不改 `COOKIE_NAMES`。`pldfltcid` 已經在清單裡。
- 3 種都不印值。log 只印名稱與有無，例如 `[appletv] login cookies pldfltcid=yes`。

## 7. 可以先做、不需要觀察的部分

- 登入成功的 log 加 1 行允許名稱的有無：`[appletv] login ok names=<n> user=<yes|no>`。現在只印名稱的數量（`src/appletv_login.rs:253`）。
- `--check` 也印同樣的 `user=`。
- 這樣 qa 與使用者不讀登入資料，也看得出登入資料有沒有 `pldfltcid`。
- 驗收不可以寫「`names=9`」。9 個名稱不一定都會出現，只看 `user=yes`。

（第 2 節 APPLETV-LOGIN 那列與第 3.1 節的候選 B、C，取自 `draft_run.py` 的 triage 草稿，triage 已核對程式與紀錄。）
