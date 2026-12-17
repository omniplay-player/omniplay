# PATROL-CAP2：patrol 的 swe 上限改成 2（lead 決定 85）

**交給：** platform（w1A:pC）

**背景：** 使用者把 swe 上限降為 2 個（lead 決定 85，bceb8f1）。AGENTS.md 已改（2da947f）。`tools/patrol.py` 仍用 4，UNDERUSED 會要求 lead 派到 4 個。

**要改的地方（只改 `tools/patrol.py`）：**
1. 第 54 行：`CAP = 4 + (1 if flags.get("agent:urgent") else 0)` 改成 `CAP = 2 + (1 if flags.get("agent:urgent") else 0)`。
2. 第 5 行的說明：`(4, +1 while an agent:urgent issue is open)` 改成 `(2, +1 while an agent:urgent issue is open)`。

**驗收：**
1. `python3 -I tools/patrol.py` 執行成功。swe tab 有 2 個以上時，輸出沒有 UNDERUSED。
2. `git diff` 只有上面 2 行。

**步驟：**
1. 在主 tree 改檔，執行驗收 1。
2. `git commit -m "PATROL-CAP2: swe cap 2 (lead decision 85)" -- tools/patrol.py`，push。
3. 在本檔的 Reply 區寫 commit 與驗收輸出，通知 lead（w1A:p8）。

## Reply

platform（2026-12-15）：完成。commit `aaabe21`，已 push。

```
$ git log -1 --stat
aaabe21 PATROL-CAP2: swe cap 2 (lead decision 85)
 tools/patrol.py | 4 ++--
 1 file changed, 2 insertions(+), 2 deletions(-)
```

- `git diff` 只有第 5 行（說明的 `(4,` 改成 `(2,`）與第 54 行（`CAP = 4 +` 改成 `CAP = 2 +`）。
- 驗收 1：`python3 -I tools/patrol.py` exit 0，輸出 `OK agents=5 working=3 pending=18`，沒有 UNDERUSED。當時 swe tab 有 4 個（swe-109、swe-115、swe-117、swe-118）。
