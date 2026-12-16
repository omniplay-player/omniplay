# 測試報告：PATROL-LEAD

- **Issue／PR：** issue #212，PR #213（head `49e99af`）
- **Review：** PASS（issue #212，獨立審查）
- **合併 commit：** `76a2b60`（`tools/issue.py merge 213 --force`）
- **核准：** lead 決定 91。PATROL-LEAD 不是 v0.4.0 的目標任務，限 head `49e99afed47600c811490700cf34919689d49764` 用 `--force` 合併。
- **日期：** 2026-12-16

## 改動檔案（合併 commit 相對 main）

```
 tools/patrol.py      | 179 +++++++++++++++++++++++++++++++++++----------------
 tools/test_patrol.py | 166 +++++++++++++++++++++++++++++++++++++++++++++++
 2 files changed, 289 insertions(+), 56 deletions(-)
```

`tools/patrol.py` 拆成函式。lead 依 `tools/hooks/roles.json` 的 pane 判定，不依 agent 名稱。swe 依名稱或 worktree 路徑判定。同一個 pane 只算 1 次，沒有 agent 的 shell 不算。`CAP = 2`，urgent 不加名額。

## 檢查程序

1. 合併經 `tools/lowload.sh --max 99 --hold 1` 取得 `nfperf.lock` 後執行（等待 1 s），再執行 `tools/issue.py merge 213 --force`。
2. 合併前確認 PR head 是 `49e99af`。
3. 單元測試用 uv 建的 Python 3.12.12 venv 執行 `tools/test_patrol.py`。
4. 合併後在主 tree 執行 1 次 `tools/patrol.py`，它只讀 herdr、GitHub issue、程序與租約的狀態，不送 prompt。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。`omniplay` 執行檔 17 passed |
| clippy | `cargo clippy --release --locked --all-targets -- -D warnings`（platform-merge） | exit 0 |
| 合併與 push | `tools/issue.py merge 213 --force` | `MERGED PR #213 (PATROL-LEAD) as 76a2b60; pushed main` |
| patrol 單元測試 | `python -I tools/test_patrol.py`（合併後的主 tree） | `Ran 22 tests`，`OK` |
| 實際巡查 | `python3 -I tools/patrol.py`（合併後的主 tree） | exit 0。只印出租約那 1 行 |
| 分類比對 | 合併前用真實的 `herdr agent list` 比對新舊判定 | 新版找到 lead `w1A:p8` 與 2 個 swe。舊版依名稱找不到 lead，swe 只算到 1 個。7 列沒有 `name` 欄位 |

- 這次的 `load_max=33.52`，本機有不屬於本專案的負載。結果都通過門檻，依決定 79 採用。

## 沒有驗證的項目

- `docs/workflow/hooks.md` 沒有跟著更新，不在這張單的範圍內。
- 各警示（BLOCKED、NO-LEAD、UNDERUSED、STALL）的實際觸發：以單元測試與 review 為準。這次巡查時沒有觸發任何警示。

## 交給 qa

- PATROL-LEAD 只改工具，不影響出貨的程式。照 issue #212 的驗收條件。
