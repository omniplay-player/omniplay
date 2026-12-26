# qa：APPLETV-LOGIN

- Issue：#1035（PR #1042）
- 合併 commit：`d7ce2714`
- 執行檔：main `d7ce2714`，用 `git archive` 取出後 build release。
- 日期：2026-12-28
- 判定：PASS。`names=5` 見第 4 節。

## 1. 登入前的 `--check`

- 指令：`omniplay login appletv --check`。沒有開視窗。
- 結果：stderr 印 `[appletv] not logged in`，結束碼 1。和 `docs/usage.md` 第 2.3 節相同。

## 2. 登入（lead 執行，使用者輸入帳密）

- 照 `handoff/CREDENTIALS.md` 的「登入」：lead 在 02:35 開 `omniplay login appletv`，使用者在專用瀏覽器內自己登入。qa 沒有開視窗，沒有看到帳密。
- 結果（lead 回報，`lead-atv-login-result.md`）：結束碼 0。stderr 只有下面 3 行與 `[appletv]` 有關：
  - `[appletv] web token ok=1`
  - `[appletv] login check status=200`
  - `[appletv] login ok names=5`
- `login check status=200`：登入時送的 `me/account` 用 PR 的 header 送到真實服務，回 200。

## 3. 登入後的 `--check`（review 備註第 2 點）

| 次 | 結束碼 | 時間 | stdout |
|---|---|---|---|
| 1 | 0 | 0.64 s | `[appletv] login ok names=5 region=tw web token ok=1` |
| 2 | 0 | 0.61 s | `[appletv] login ok names=5 region=tw web token ok=1` |

- `region=tw`：`me/account` 回應的地區。這組 header（APPLETV-OBS6 的名稱，少 `priority`）對真實服務可以用。
- 沒有開視窗。執行後沒有留下專用瀏覽器的程序（`pgrep` 0 個）。
- 2 次的 stderr 都只有 `[appletv] web token ok=1`，沒有 token、cookie 的值。

## 4. 登入資料的檔案

- 只看權限，沒有讀內容。
- `~/.config/omniplay/appletv` 是 700，`cookies.json` 是 600。和 `docs/usage.md` 相同。
- `names=5`：允許清單有 9 個名稱，這次存了 5 個。REQ-ATV-002 只要求「最多這 9 個」，所以不算 FAIL（lead 判斷）。
- 缺哪 4 個：`--check` 只印數量，不印名稱，所以 qa 沒有記。lead 推測是播放或目錄操作時才設的 cookie。#1036 的驗收會確認子清單要的 cookie 有沒有。

## 5. 沒有測的項目

- 登入失效與背景更新：這次登入有效，沒有出現 401。
- `5 分鐘內沒有登入` 與 `找不到瀏覽器`：要真實帳號的視窗或移除瀏覽器，這次沒有做。看 PR 的 CI。
