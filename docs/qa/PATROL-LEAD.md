# qa 報告：PATROL-LEAD

- **Issue／PR：** issue #212，PR #213（合併 commit `76a2b60`）
- **版本：** 改前 `76a2b60^1`，改後 `76a2b60`。2 版的 `tools/` 都用 `git archive` 取出。主 tree 的 `tools/patrol.py`、`tools/test_patrol.py` 和 `76a2b60` 相同。只改工具，qa 沒有 build。不是 rc。
- **日期：** 2026-12-16
- **執行環境：** Python 3.14.10，`python3 -I -B`。qa 只呼叫 `classify()`、`evaluate()` 與單元測試，另讀 1 次 `herdr agent list`（只讀）。qa 沒有執行 `patrol.py` 的 `main()`，沒有送 prompt。
- **結論：** PASS（issue #212 的驗收）。

## 結果

| 驗收 | 結果 | 證據 |
|---|---|---|
| 依 `roles.json` 的 pane 找 lead，不依名稱 | PASS | 真實的 `herdr agent list`：59 列，其中 53 列沒有名稱。新版找到 lead `w1A:p8`（名稱是 `null`）。qa 案例 1、2：沒有名稱的 lead 照常判定 |
| 沒有名稱的 lead 閒置時產生 UNDERUSED、STALL | PASS | 案例 1：lead `idle`，有 Pending，沒有 swe：`STALL`、`UNDERUSED`。案例 2：lead `done`，1 個 swe 工作中：`UNDERUSED` |
| lead 工作中不誤報 | PASS | 案例 3：lead `working`，有 Pending，0 個 swe：沒有警示 |
| lead 缺席時明確提示 | PASS | 案例 4（lead 的 pane 只有 shell）、5（pane 不在清單）、7（同名 pane 在其他 workspace）：`NO-LEAD`。案例 6（`roles.json` 的 lead 在其他 workspace）：`NO-LEAD w2B:p1 (not in workspace w1A): ...` |
| swe 依名稱與工作目錄判定，pane 去重，排除 shell | PASS | 案例 8：沒有名稱、工作目錄在 swe worktree 的 agent 算 swe。同一個 pane 2 列只算 1 次。worktree 中的純 shell 不算。其他 workspace 的 swe 不算。案例 12：`nf-review`、`swe-12x`、`myswe-1` 都不算 swe |
| 等 review 的 swe 占名額 | PASS | 案例 9：2 個 swe 是 `idle`／`done`（等 review），名額 2/2，不報 `UNDERUSED`。沒有人工作，所以報 `STALL` |
| 名額上限 2，urgent 不加 | PASS | `CAP = 2`。改前是 `2 + (1 if agent:urgent)`，改後拿掉 urgent。案例 10：3 個 swe 工作中，沒有警示 |
| 保留既有巡查項目 | PASS | 改前的 `BLOCKED`、`STALL`、`UNDERUSED`、`AWAIT-USER`、`LEASE`、`CLOSEABLE-TAB`、`HUNG`、`OK` 都還在，`agent:hold` 照舊不算 Pending。新增 `NO-LEAD`。案例 13：沒有名稱的 lead 卡在對話方塊時報 `BLOCKED w1A:p8 lead`（用角色名稱） |
| 單元測試 | PASS | `python3 -I -B tools/test_patrol.py`（`76a2b60`）：`Ran 22 tests`，`OK` |

- qa 的 13 個案例：13 個符合預期，0 個不符。

## 說明

- 真實清單用新版判定：workspace `w1A` 有 9 個 agent（每個 pane 1 個），swe 2 個（`w1A:pAP` swe-117、`w1A:pAS` swe-118）。
- `docs/workflow/hooks.md` 沒有更新（platform 報告已列出，不在本任務範圍）。

## 沒有驗證的項目

- `main()` 的實際巡查：以 platform 的結果為準（exit 0，只印出租約那 1 行）。`main()` 會讀 pane 的畫面與 GitHub issue，qa 沒有執行。

## 原始資料

- scratchpad 的 `patrol/qa_cases.py`（qa 的 13 個案例）、`patrol/agents.json`（只讀的 agent 清單）、`patrol/old/`、`patrol/new/`。
