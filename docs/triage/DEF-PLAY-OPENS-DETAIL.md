# DEF-PLAY-OPENS-DETAIL：按「播放」卻開了詳細頁

- 日期：2026-12-20
- 交接單：`wt/lead-build/play-opens-detail-triage.md`（含補充：展開卡片的 ▶ 直接播放，⌄ 開詳細頁）
- 範圍：使用者的 build 7fb2226d。從 `git archive` 取出後 build，用假資料與 `tools/headless.sh` 重現，暫時的 HOME 與 XDG 變數。讀使用者的 log（過濾後，只讀 `[browse]`、`[ui]` 行），沒有對程序送訊號或輸入，沒有送 Netflix 請求。

## 1. 結論

- **根因：主打區的「播放」與展開卡片的 ▶ 借用詳細頁來播放。**
  - `src/browse_home.rs` 353 行 `open_then_play`：先 `open_details`（把詳細頁放進頁面堆疊），等詳細資料與集數讀完，再 `request_play`。
  - 原因是播放流程只從詳細頁的狀態讀資料：`request_play`（`src/browse.rs` 2809 行）、`play_title`（2837 行，開始位置與回報用的 id）、`after_play`（2970 行）都讀 `Model::details`。
  - 詳細頁在堆疊中，所以會畫出來（畫不畫由 `page() == PageKind::Details` 決定）。
- **使用者看到的 2 個現象：**
  1. 按下後，先出現詳細頁（「載入中…」，之後是選集清單），資料讀完才開始播放。使用者的 log 中這段是 269～765 ms。
  2. 播放結束後回到詳細頁與選集清單，不是回到首頁。要再按 `Esc` 才回首頁。
- **播放本身有開始。** 選的集照 REQ-UX-011（有進度的集），和卡片顯示的集相同。
- 使用者截圖的那 1 次（影集、「繼續播放 第 1 季第 6 集」）在 log 是 `card info`，也就是卡片右邊的 ⌄。照 REQ-BRW-020，它本來就開詳細頁。log 沒有記點選的位置，所以不能確定使用者想按的是哪 1 個鍵。

## 2. 重現（假資料，7fb2226d）

| 入口 | log | 畫面 |
|---|---|---|
| 卡片 ▶，滑鼠 | `card play` → `page=details open` → 514 ms 後 `page=details ready` → 1003 ms 後 `play request` | 按下後 300 ms 的截圖：詳細頁，「載入中…」 |
| 卡片 ▶，`Tab` 再 `Enter` | `card focus button=play` → `card play` → `page=details open` → 1009 ms 後 `play request` | 同上 |
| 主打區「播放」，滑鼠 | `billboard play` → `page=details open` → 501 ms 後 `play request`（電影） | 同上 |
| 主打區「播放」，`↑` 再 `Enter` | `focus billboard=play` → `billboard play` → `page=details open` → 510 ms 後 `play request` | 同上 |

- 4 種都在播放結束後印 `page=details back from play`。截圖是詳細頁與選集清單。再按 1 次 `Esc` 才印 `page=home back`。
- 假資料每個請求慢 500 ms（`config.json`），所以影集要等 2 個請求（詳細資料、集數），約 1 秒。

## 3. 使用者的 log（7fb2226d）

| 時間 | 按的鍵 | 開始播放前顯示詳細頁的時間 | 播放後 |
|---|---|---|---|
| 11.718 | `card play` | 585 ms | 回到詳細頁，3.7 秒後回首頁 |
| 67.970 | `card play` | 269 ms | 回到詳細頁，15.9 秒後回首頁 |
| 118.702 | `card play` | 498 ms | 回到詳細頁，1.9 秒後回首頁 |
| 162.009 | `card info` | 沒有播放（⌄） | 使用者捲動選集清單 |
| 265.317 | `card play` | 765 ms | 回到詳細頁，2.7 秒後回首頁 |
| 307.661 | `card info` | 沒有播放（⌄） | |
| 325.225 | `card play` | 317 ms | |

- 5 次 ▶ 都經過詳細頁。2 次 ⌄ 照 REQ 開詳細頁。

## 4. 修正交接單（交 lead 派工）

**做法：** 直接播放時，詳細資料只當資料用，不放進頁面堆疊。播放結束回到原本的首頁。

**Scope：** `src/browse_home.rs`（`open_then_play`、`billboard_play_check`），`src/browse.rs`（`DetailsState`、`after_play`、取消與失敗的處理、單元測試）。

**步驟：**

1. `DetailsState` 加 `direct: bool`。`open_then_play(play = true)` 建立 `DetailsState` 時設 `direct = true`，不執行 `self.stack.push(PageKind::Details)`。其他欄位與請求照舊，`request_play`、`play_title` 不用改。
2. 讀取中：
   - 不畫詳細頁。顯示開始播放的等待畫面。UX-LOADING（REQ-UX-070，design-204，issue #400）的載入畫面要從按下 ▶ 時就出現，不是從 `play request` 才出現。2 個任務改到同 1 段流程，lead 決定順序。
   - `Esc` 取消：清掉 `details` 與 `play_pending`，留在首頁，焦點與捲動位置不變。log 印 1 行 `play direct cancel id=<id>`。
   - 其他輸入（滑鼠、方向鍵）在讀取中不改首頁的狀態。
3. 讀取失敗（`billboard_play_check` 的 `Err`）：把詳細頁放進堆疊並顯示，讓使用者在詳細頁的錯誤畫面重試。log 照舊印 `billboard play dropped`。
4. 播放結束、取消或開始失敗後（`after_play`）：`direct` 時清掉 `details`，回到首頁，焦點與捲動位置和按下前相同。不重讀詳細資料。log 印 `page=home back from play id=<id>`。
5. 開始播放的 log 加 `direct=true`，例如 `play request id=… title=… direct=true`。
6. 卡片本體與 ⌄ 照舊開詳細頁（REQ-BRW-020）。卡片本體在網頁版的行為等 NF-OBS-NEXT 第 52 項（UX-CLICK-PLAY）。

**驗收：**

- 單元測試（`browse` 的 Model 測試）：
  - 卡片 ▶（影集）：按下後 `page()` 仍是 `Home`。詳細資料與集數讀完後有 `play request`，集 id 和卡片的目前集（`Cur::Ready` 的 id）相同。
  - 主打區「播放」（電影）：同上，沒有 `PageKind::Details`。
  - `after_play` 後：`page()` 是 `Home`，`details` 是 `None`，焦點與捲動位置和按下前相同。
  - 讀取中按 `Esc`：沒有 `play request`，`details` 是 `None`。
  - 讀取失敗：`page()` 是 `Details`，有錯誤畫面。
- `tools/headless.sh` 加 `browse --fake`，第 2 節的 4 種入口各 1 次：
  - log 沒有 `page=details open`，有 `direct=true`。
  - 按下後 300 ms 的截圖沒有詳細頁。
  - 播放後按 `Esc`，log 有 `page=home back from play`，沒有 `page=details back from play`。
- qa 的 Netflix 實測（lead 安排租約）：卡片 ▶ 與主打區「播放」各 1 次，結果同上。開始位置是卡片顯示的集與進度。

**測試指令：** `cargo test --release --lib browse::tests`

## 5. 不改的部分

- REQ-BRW-024「播放結束回到詳細頁」只適用從詳細頁開始的播放。從首頁直接播放時回到首頁。sa 要在 REQ-BRW-024 或 REQ-UX-001、REQ-UX-004 補這 1 句。
- 選集規則（REQ-UX-011）不改。
