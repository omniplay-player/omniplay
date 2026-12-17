# qa 報告：DEF-DSN-EPNUM 驗收 2、3（Disney+ 帳號實測）

- **Issue：** #296（PR #299）
- **合併 commit：** `4332a16`。執行檔：main `e0f5dc5` 的 release build，用 `git archive` 取出後 build，30948016 bytes。
- **日期：** 2026-12-17
- **方式：** Disney+ 租約（lead 發）。`nflease.py run --service disney -- tools/headless.sh <執行檔> browse` 開 1 次。按鍵腳本用下方向鍵移到 Disney+ 分區的 row 21，依序開第 2～5 張卡片的詳細頁，各停 12 秒。沒有播放。
- **截圖：** 沒有截圖（lead 決定）。只用 log 判讀。畫面上的集清單由使用者在自己的 `omniplay-dev browse` 確認。

## 結果：PASS（集清單的畫面由使用者確認）

| 驗收 | 片子（entity id 前 8 碼） | log | 判讀 |
|---|---|---|---|
| 2 使用者回報的影集 | `3f1e307c` | `seasons count=1`，`season index=0 number=1`。`[disney] getSeason: episode number is a string`。沒有 `episode number by position` 行。`play pick season=1 episode=1`，這一集的 id 前 8 碼是 `2d917eb1`（和 triage 記的 deeplink id 相同） | 集數從欄位讀到，欄位值是字串。播放鍵是第 1 季第 1 集 |
| 3 另 1 部影集 | `deffbf55` | `seasons count=1`，`number=1`。沒有 `by position` 行。`play pick season=1 episode=1` | 集數不是 0 |
| 3 另 1 部影集 | `2ec24dc1` | 同上，`play pick season=1 episode=1` | 集數不是 0 |
| — | `e98a054e` | 電影，沒有季 | 不適用 |

- `is a string` 行每個程序只記 1 次。第 2、3 部的欄位是不是字串，log 讀不出來。
- `by position` 行 0 行，所以沒有 `visuals` 欄位清單。triage 不用依它更新 `docs/disney/research.md`。欄位值是字串這點可以補進去。
- 集清單是 1、2、3、4：log 只記焦點的序號，不記集數。這一項由使用者確認畫面。
- 開詳細頁時 log 有 `page=details kind=show (card=episode)`：首頁卡片的種類和詳細頁不同時，程式照詳細頁改正（DEF-DSN-SHOWKIND 的行為）。
- license：`license ok` 0 行。log 沒有 `panic`。

## 原始資料

- qa scratchpad 的 `card/dsn.log`，本機，沒有 commit。
