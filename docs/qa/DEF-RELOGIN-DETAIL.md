# qa 報告：DEF-RELOGIN-DETAIL

- **Issue：** #502（PR #505）
- **合併 commit：** `e4da5553`（0.13.0）。測試報告 commit `ceac36a2`。
- **版本：** v0.13.0-rc.1（`e17f1cf9`）
- **日期：** 2026-12-24
- **方式：** `~/.local/bin/omniplay-rc`（v0.13.0-rc.1）加主 tree 的 `tools/headless.sh`，`browse --fake tests/fixtures/browse --fake-delay-ms 0`。用 REQ-MSV-040 的注入 `NFVIEW_FAKE_AUTH_EXPIRED`。`HOME` 與 XDG 目錄都是暫時目錄。先跑 1 次沒有注入的，寫目錄快取。重新登入成功用 `touch` 假的登入資料檔（`fake/netflix/cookies.json`、`fake/disney/login.json`）。沒有用真實帳號。
- **判定：** PASS

## 結果

| 驗收 | 步驟 | log | 判定 |
|---|---|---|---|
| 1. 詳細頁的 `details` | Netflix 失效。滑鼠停在失效分區的電影卡片上，點展開卡片的資訊區 | `page=details open id=81026`，約 0.02 秒後 `login expired service=netflix part=details`、`relogin open service=netflix id=- from=Details` | PASS |
| 1. 搜尋（Netflix） | Netflix 失效。搜尋「卡片」 | `login expired service=netflix part=search`，同一毫秒 `relogin open … from=Search`。Disney+ 的群組照常顯示結果 | PASS |
| 1. 搜尋（Disney+） | Disney+ 失效，同上 | `login expired service=disney part=search`、`relogin open service=disney … from=Search`。Netflix 的群組有 5 個結果 | PASS |
| 1. 不顯示原始錯誤 | 搜尋時畫面開著的截圖 | 只有重新登入畫面：「請重新登入 Netflix」、指令 `omniplay login netflix`、「重新檢查（Enter）」、「取消（Esc）」 | PASS |
| 2. 卡片展開不開畫面 | Netflix 失效。滑鼠停在 2 張卡片上 | 每張 `card details login expired service=netflix id=<id> (no screen)`，卡片照常完全展開，沒有 `relogin open` | PASS |
| 3. 檢查成功回到詳細頁 | 詳細頁的畫面開著時 `touch` 登入資料檔 | `relogin check via=mtime`，`lifted`，`page=home ready rows=11`，`relogin ok`，`relogin reload details service=netflix id=81026`，`page=details ready`。和開畫面前是同一部片 | PASS |
| 3. 檢查成功重搜 | 搜尋的畫面開著時 `touch` | Netflix：`relogin reload search service=netflix term_len=2`，`page=search ready service=netflix count=5`。Disney+：`relogin reload search service=disney`，`page=search ready service=disney` | PASS |
| 4. 取消回到原本的畫面 | 詳細頁的畫面按 `Esc` | `relogin cancel`，`page=home back top=0`，詳細頁關閉，回到首頁 | PASS（見備註 1） |
| 4. 搜尋取消 | 搜尋的畫面按 `Esc`，再按 `F5` | 群組顯示「Netflix 搜尋失敗（…）。按 F5 重試。」與「重試」。`F5` 再搜，畫面再開 1 次 | PASS（見備註 2） |
| 5. 其他錯誤照舊 | 沒有實測 | 單元測試 `details_other_error_keeps_retry`。rc.1 的 `cargo test` 通過（1132＋30 passed） | 沒有實測 |
| 選集與集清單 | 沒有實測 | 注入從啟動就讓所有讀取失效，影集的詳細頁先在 `details` 開畫面。`seasons`、`episodes` 只有單元測試 `relogin_on_details_and_seasons` | 沒有實測 |

## 備註

1. 用滑鼠點卡片開詳細頁，取消後的鍵盤焦點是 `row=3 col=0`。這是點選前鍵盤焦點的位置，不是點的卡片（`col=2`）。設計文件寫「焦點不變」，和結果相同。
2. 搜尋取消後，群組的訊息含原始錯誤字串 `catalog: not logged in (run omniplay login netflix)`。設計文件寫：取消後群組顯示失敗與「重試 (F5)」。驗收 1 只要求開畫面時不顯示原始錯誤。
3. 失效分區的卡片：用鍵盤 `Enter` 時直接開重新登入畫面（`from=Home`，原有的行為）。用滑鼠點展開卡片時先開詳細頁，再開畫面（`from=Details`）。2 種都會開同一個畫面，結果相同。
4. 搜尋頁的 `relogin ok` 之後，焦點在搜尋欄。腳本送的 `q` 變成文字，程式到 120 秒的時限才結束。這是腳本的問題，不是缺陷。

## v0.13.0-rc.2

- **版本：** v0.13.0-rc.2（`0c4e0dbc`）
- 重跑詳細頁的路徑（rc.1 的驗收 1、2、3）。方式和 rc.1 相同：`omniplay-rc`（指向 v0.13.0-rc.2）、假資料、`NFVIEW_FAKE_AUTH_EXPIRED=netflix`，12 秒時 `touch` 假的登入資料檔。
- log：
  - 卡片展開：`card details login expired service=netflix id=81026 (no screen)`。
  - 點資訊區：`page=details open id=81026`，`login expired service=netflix part=details`，`relogin open service=netflix id=- from=Details`。
  - `touch` 後：`relogin check via=mtime`，`relogin ok`，`relogin reload details service=netflix id=81026`，`page=details ready`。
- rc=0，沒有 panic。
- 判定：PASS（假資料）。
