# qa：DEF-NF-MIDPLAY-RELOGIN

- Issue：#1056（PR #1068）
- 合併 commit：`2daf6734`
- 執行檔：main `2daf6734`，用 `git archive` 取出後 build release。
- 日期：2026-12-28
- 判定：PASS（驗收第 5 點）。

## 1. 方式

- 指令：`tools/headless.sh <執行檔> browse --fake tests/fixtures/browse --fake-fail license:20:60`。
- 環境：用暫時的 HOME、XDG_CONFIG_HOME、XDG_DATA_HOME、XDG_CACHE_HOME，`NFVIEW_UI_LAYOUT=1`。
- 截圖只在 scratchpad，看完已刪除。
- 操作（`NFVIEW_UI_SCRIPT`）：
  1. 第 2 s 按 `Enter`，進設定檔。
  2. 第 6 s 按 `Right`，首頁第 1 張是 Disney+ 的片，所以先往右。
  3. 第 7 s 按 `Enter`，開 81145 的詳細頁。
  4. 第 9 s 按 `Enter`，播第 1 集 95145000。
  5. 第 34 s 按 `Esc`。

## 2. 結果

| 時間 | log | 意思 |
|---|---|---|
| 10.059 s | `playing id=95145000 title=81145 start_ms=1057 attempt=1` | 開始播放 |
| 20.024 s | `[fake] license login expired (injected) at 20.024s` | 播放中的 license 請求回登入失效 |
| 19.793 s | `play login expired id=95145000 start_s=7 refresh=true` | 停止播放，記下位置 7 s，要背景更新 |
| — | `[events] stop position=7 ok` | 停止的回報 |
| 19.860 s | `play end id=95145000 via=login license released report_ms=0 release_ms=66` | 停止時釋放 license |
| — | `[fake] background update failed (fake)` | 背景更新 1 次，假資料一定失敗 |
| 19.869 s | `play error id=95145000 (登入已失效。請執行 omniplay login netflix 重新登入。)` | 失敗的原因 |
| 19.869 s | `login expired service=netflix part=play`，`layout expired bars=netflix@48,452,1184,44` | 首頁有「登入已失效」列 |
| 19.869 s | `relogin open service=netflix id=81145 from=Home` | 開重新登入畫面，帶這部片 |
| 34.001 s | `relogin cancel service=netflix` | 按 `Esc` 關掉畫面 |

- `[fake]` 那 1 行的時間從程式啟動算，其他行的 `t=` 從 browse 開始算，所以時間的先後和表的順序不同。
- 重新登入畫面：「請重新登入 Netflix」，有「重新檢查（Enter）」與「取消（Esc）」（截圖）。
- 畫面上沒有顯示位置。位置在 log 的 `start_s=7`。
- 播放的結果：178 幀，掉 0，`decode_errors=0`。
- log 沒有 cookie、token。

## 3. 沒有測的項目

- 背景更新成功後從停止的位置重開：假資料的背景更新一定失敗，這條路只有單元測試（PR 內文「給 qa」）。
- 重開後又失效：同上。
- 真實帳號：測試不故意讓登入失效。
