# qa 報告：UX-MYLIST-NF

- **Issue：** #510（PR #513）
- **合併 commit：** `c3c54d13`（0.14.0）。執行檔：main `58889d0e` 用 `git archive` 取出後 build（32567504 bytes）。
- **日期：** 2026-12-24 01:08～01:15
- **方式：** 租約 UX-MYLIST-NF+NF-OBS-LINKS。`tools/nflease.py run -- tools/headless.sh <執行檔> browse`，用真實的登入狀態（omniplay 自己讀）。不播放，沒有 license。log 寫檔前過濾。
- **片子：** 《沙丘》（81199139，電影）。開始前不在「我的清單」。
- **確認方式：** 每一步之後執行 `catalog home 40 60`，讀種類 `queue` 那一排的 id。只記 id 與片名。
- **判定：** PASS

## 結果

| 步驟 | log | 服務端的「我的清單」 | 判定 |
|---|---|---|---|
| 開始前 | － | 9 部，沒有 81199139 | － |
| 搜尋「沙丘」，開第 1 個結果的詳細頁 | `page=details open id=81199139 kind=movie`，`mylist details … button=add` | － | － |
| `Tab` 移到「＋」，按 `Enter` | `list send id=81199139 add=true via=details`，`[catalog] list op=AddToPlaylist track_id=no`，`button=remove`，`list done … add=true in_list=true ms=204`，`list row tab=home … op=insert row=4 items=10` | 10 部，第 1 部是 81199139 | PASS |
| 再開同一個詳細頁 | `button=remove`（顯示已在清單） | － | PASS |
| 按 `Enter` 移除 | `list send … add=false via=details`，`[catalog] list op=RemoveFromPlaylist track_id=no`，`button=add`，`list done … add=false in_list=false ms=182`，`list row … op=remove row=0 items=9` | 9 部，和開始前的 id 與順序相同 | PASS |

- 2 次都沒有 `retry`、錯誤、`HTTP 404`、panic。
- 最後狀態和開始前相同：81199139 不在清單，其他 9 部的順序不變。
- 加入後，`catalog home` 的 `queue` 排從第 5 排移到第 1 排。移除後回到第 5 排。這是服務的排序。

## 備註

1. `trackId`：2 次都是 `track_id=no`，送出 `null`。服務接受，加入與移除都成功。詳細頁已讀到 `Details`，但這部片沒有 `track_id`。有 `track_id` 的片子沒有實測。
2. 第 1 次移除沒有執行：`nflease.py run` 要求 2 次執行之間隔約 276 秒（`next license allowed in 268 s`），程式沒有啟動，rc=1。等待後重跑成功。
3. 只測了詳細頁的「＋」（`via=details`）。預覽卡上的按鈕（`via=card`）沒有實測。

## v0.14.0-rc.1

- **版本：** v0.14.0-rc.1（`8c028fb5`）
- 執行檔：`omniplay-rc`，`--version` 是 `8c028fb5`。假資料，不用租約，不改帳號的清單。每次執行都設暫時的 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`。
- 一行試播：開「我的片單」排第 1 部（81082）的詳細頁，點 2 次「＋」按鈕。
  - 開啟時：`mylist details id=81082 button=remove`。畫面是打勾的按鈕。
  - 第 1 次點：`button=busy`，`[fake] list id=81082 add=false items=25`，再變成 `button=add`。
  - 第 2 次點：`button=busy`，`[fake] list id=81082 add=true items=26`，再變成 `button=remove`。
  - 不在清單的片子（89305）：詳細頁開啟時是 `button=add`。
- rc=0，沒有 panic。
- 判定：PASS（假資料）。
