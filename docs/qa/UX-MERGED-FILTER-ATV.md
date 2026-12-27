# UX-MERGED-FILTER-ATV 驗收（#1122，qa-p）

**qa-p：** PASS

- 版本：omniplay 0.24.0 (eecf25f5)
- 日期：2026-12-27
- 結論：有做的條件都通過。畫面實測只涵蓋 Netflix 加 Disney+。**Apple TV 的篩選項目、3 個服務輪流與 Apple TV 的來源標示沒有在畫面上看過**，這部分的依據只有測試原始碼與 PR 的 CI。
- 未執行的條件：
  - 條件 1 的 Apple TV 部分（畫面上的「Apple TV」項目、log 的 `filter=appletv`）：未執行（要互動的 qa）。
  - 條件 2 的 3 個服務部分（Netflix、Disney+、Apple TV 輪流與來源標示）：未執行（要互動的 qa）。
  - 原因：`browse --fake` 只載入 Netflix、Disney+、YouTube 的假目錄（`src/bin/omniplay/commands/browse.rs` 第 120～176 行）。Apple TV 只在沒有 `--fake` 時加入，要登入資料或地區設定。

## 實測指令

`tools/headless.sh env NFVIEW_UI_SCRIPT='…' ./target/release/omniplay browse --fake tests/fixtures/browse`

用按鍵開搜尋頁、輸入「海」、用方向鍵與 `Enter` 換篩選、開「我的清單」，每一步截圖。log：`services netflix,disney`、`view mode=merged source=default`。

## 各條件

### 1. 篩選項目與 `filter=`：有做的部分通過

- 搜尋頁的篩選是「全部｜Netflix｜Disney+」。只列已加入的服務，沒有 Apple TV 項目。
- log：`merged list page=search filter=all items=11`、`filter=netflix items=6`、`filter=disney items=5`。
- 焦點在最後一項 Disney+ 時再按 `→`，焦點仍是 `filter=disney`。
- Apple TV 部分未執行。測試 `merged_search_three_services` 的斷言包含 4 個項目與 `[ui] merged list page=search filter=appletv items=3`。`merged_search_filter_lists_only_the_services_added` 斷言只加入 Netflix 與 Apple TV 時是「全部、Netflix、Apple TV」，只有 1 個服務時沒有篩選。

### 2. 輪流順序與來源標示：2 個服務通過，3 個服務未執行

- 「全部」的 11 張卡片依序是 Netflix、Disney+ 各 1 張輪流。Disney+ 的 5 張用完後，最後 1 張是 Netflix。
- 每張卡片左上角有來源標示「Netflix」或「Disney+」。
- 選 Netflix 後只剩 6 張 Netflix 卡片，選 Disney+ 後只剩 5 張 Disney+ 卡片，順序和「全部」中的相對順序相同。
- Disney+ 的結果先到（`ms=6`，`items=5`），Netflix 後到（`ms=500`，`items=11`）。
- 3 個服務的順序只有 `merged_search_three_services` 的斷言：`netflix-0, disney-0, appletv-0, netflix-1, appletv-1, appletv-2`。

### 3. REQ-MSV-074 驗收 (7)(8) 有 `cargo test`：通過

- (7)：`merged_search_three_services`（`src/browse.rs:21371`）。
- (8)：`merged_search_filter_lists_only_the_services_added`（`src/browse.rs:21417`）。
- 本次沒有執行 `cargo test`（不在可用指令內）。執行結果引用 PR #1125 的 CI（見條件 6）。
- (7) 的「每張卡片有來源標示」：這 2 個測試沒有斷言標示。PR 審查的註記相同。

### 4. 2 個服務的 settle 測試與順序：通過

- `merged_search_two_services_keep_the_shown_card`（`src/browse.rs:21462`）斷言結果是 `["N0", "D0", "N1", "D1"]`。
- PR #1125 內文寫出順序 [N0,D0,N1,D1]，N0 的位置不變。

### 5. 我的清單不改、鍵盤操作、不用品牌配色：通過

- 我的清單的篩選仍是「全部｜Netflix｜Disney+」。
- log：`page=my filter=all items=23`（netflix=20、disney=3）。
- 在搜尋頁選 Netflix，回首頁，只用鍵盤開「我的清單」：`filter=netflix items=20`，卡片都是 Netflix。
- 在我的清單用 `↑`、`→`、`Enter` 換成 Disney+：`filter=disney items=3`，卡片都是 Disney+。
- 搜尋頁的篩選全程只用鍵盤完成（`↓`、`→`、`Enter`）。滑鼠點篩選沒有實測。
- 篩選的選取狀態是灰底與白框，沒有服務的品牌配色。
- 「篩選是 Apple TV 時我的清單照全部顯示」未在畫面上執行。測試 `my_list_with_the_appletv_filter_is_all`（`src/browse.rs:21441`）斷言這一點。

### 6. PR 的 CI：通過（引用）

- PR #1125 已合併。審查留言貼的 `gh pr checks 1125` 輸出：arch pass 3m17s、linux pass 16m45s、regress-index pass 1m55s、windows pass 7m29s。
- platform 留言：`merged into main as 66ce5284（build／test／clippy PASS）`。
- 本次沒有自己查 CI：`gh pr checks` 被指令清單拒絕。

## 備註

- 有 2 次執行的按鍵腳本寫錯（開頭多按 `Enter`、首頁少按 1 次 `↑`），進到詳細頁而不是目標頁面。已改腳本重跑，上面的觀察不用這 2 次的目標結果。其中的操作只用假目錄與公開測試內容。
- 要補 Apple TV 的畫面實測，需要有 Apple TV 的互動 qa，或先讓 `--fake` 支援 Apple TV 假目錄。PR 內文也寫了 `tests/fixtures/browse` 沒有 Apple TV 的假資料。
