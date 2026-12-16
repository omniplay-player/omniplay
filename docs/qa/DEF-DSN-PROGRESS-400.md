# qa 報告：DEF-DSN-PROGRESS-400（帳號驗收 5、6）

- **Issue／PR：** issue #277，PR #279（合併 commit `f88be48`）
- **版本：** platform 合併時 build 的執行檔（`../wt/platform-merge`，HEAD `643482a`，`src`、`Cargo.toml`、`Cargo.lock` 和 `f88be48` 相同），複製到 qa 的 scratchpad。sha256 開頭 `c2a9736e932bdb95`，30766800 bytes。qa 自己的 build 要 40 分鐘以上，租約內來不及，所以停止。
- **日期：** 2026-12-17 04:20～04:44
- **租約：** Disney+ 主租約 `DEF-DSN-PROGRESS-400`（04:20:25 發，04:44 歸還）。
- **其他程序：** 使用者的 `omniplay-dev browse`（PID 44082，`6825803`）執行中。照決定 107 第 6 項記錄，沒有停止它。
- **判定：** 驗收 5 PASS。驗收 6 **[不確定]**（見下方）。

## 驗收 5：進度回報不再回 HTTP 400

- 片子：DEF-DSN-MULTIMAP 那一集（`<title>`）。指令 `play https://www.disneyplus.com/play/<id>`，`NFVIEW_DSN_PROGRESS_VALIDATE=1`，`NFVIEW_UI_SCRIPT='300:key=q'`。經 `tools/nflease.py run --service disney` 與主 tree 的 `tools/headless.sh`。
- 04:27:11 開始，04:32:14 結束，結束碼 0。

| 項目 | 結果 |
|---|---|
| `playbackStarted` | `[disney] progress playbackStarted sent` |
| `playbackHeartbeat` | `sent` 9 次 |
| `playbackEnded` | `sent`（`license released` 之後），`waited 308 ms for the last events` |
| `progress: HTTP 400` | 0 行（v0.4.0-rc.1 是每個事件都 400） |
| validate | `[disney] progress validate: HTTP 403, errors 1: not-entitled@-` |
| 播放 | 從 0 秒開始。`frames: shown=7154 dropped=0`，`span=298.87s`，`avg_fps=23.93`。第 300 秒按 `Q`，`license released`，`release_ms=8` |
| log | `Bearer`、`eyJ`、`hmac=`、`psid=`、`aid=`、`did=`：0 行 |

- validate 端點回 403 `not-entitled`，錯誤的欄位路徑是 `-`（沒有欄位）。這個用戶端沒有用 validate 端點的權限 **[不確定]**。實際的進度回報都是 `sent`。交 lead 轉 triage。
- 第 1 次指令用了裸 id（`play 6a72054a-…`），omniplay 把它當成頁面 id：`getPage: HTTP 404, error code explore-not-supported`，04:22:03 結束。沒有 license 請求。改用 `/play/` 網址後正常。

## 驗收 6：網頁版的「繼續收看」

- 播放前（04:21:55）：9335 的首頁有「繼續收看」排，6 個連結（3 部片，每部 2 個連結）。這部片不在排中，目錄 API 的回應也沒有這部片的 id。
- 停止後 10 分鐘（04:42:48）：同樣 6 個連結、3 部片，沒有這部片。3 張卡片的剩餘時間和播放前的片相同（qa 只在 scratchpad 記片名）。
- **問題：** 9335 的網頁版顯示「您的內容分級設定為 PG」，「繼續收看」的 3 部片都是普遍級的片。omniplay 用的是設定檔 #2（`remembered #2`）。網頁版和 omniplay 可能不是同一個設定檔 **[不確定]**。不切換設定檔，所以沒有改用網頁版確認。
- **omniplay 端的確認（04:43:49，`browse`，不播放）：** 設定檔 #2 的 Disney+「繼續收看」排（第 21 排，43 個）。前 5 個的 id 和 01:45（v0.4.0-rc.1，DSN-ACCT-1 的 e）完全相同，第 1 個仍是 e 播的影集。剛播的這部片沒有出現在前 5 個。前 5 個的 `pct` 都是 `-`。
- 判讀：
  - 進度如果有儲存，剛播的片可能排在第 1 個。結果沒有，所以可能沒有儲存 **[不確定]**。
  - 「繼續收看」的排序是否依最近觀看、更新要多久，qa 都不確定。
- 結論：驗收 6 **[不確定]**。要確認時，需要 lead 讓網頁版用設定檔 #2，或由 triage 指定別的確認方法。

## 沒有驗證的項目

- 驗收 6 的位置差（小於 60 秒）：沒有找到這部片的進度，沒有比較。
- 驗收 1～4（單元測試）、clippy、regress：以 platform 的結果為準（`docs/test-reports/DEF-DSN-PROGRESS-400.md`）。

## 原始資料

- qa scratchpad 的 `prog400/play.log`、`prog400/b.log`、`prog400/cw-before.json`、`prog400/cw-after.json`、`acct/web_cwpos.mjs`、`acct/web_cwrow.mjs`（本機，沒有 commit）。截圖寫完報告後刪除。
