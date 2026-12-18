# qa 報告：UX-MYLIST

- **Issue：** #326（PR #328）
- **合併 commit：** `88fc8917`。執行檔：用 `git archive` 取出後 build，大小 31067904 bytes，和 platform 的報告相同。
- **日期：** 2026-12-17
- **方式：** REQ-UX-007 用假資料實測，詳細頁與展開卡片各 1 次，加上清單原本是空的情況（lead 在 #326 的留言）。指令是 `browse --fake tests/fixtures/browse`，加主 tree 的 `tools/headless.sh`。每次用新的暫時 `HOME` 與 4 個 XDG 變數。設 `OMNIPLAY_NO_AUDIO=1` 與 `NFVIEW_UI_LAYOUT=1`。只用按鍵操作，沒有點按鈕。截圖只在 qa scratchpad，判讀後刪除。
- **不在本報告：** 真實帳號的選做項目，等 Netflix 寫入的任務。

## 結果：PASS

| 項目 | 腳本 | log | 截圖 |
|---|---|---|---|
| 詳細頁加入 | 設定檔 #1，下、右、右、`Enter` 開 81021 的詳細頁，`Tab`、`Enter` | `t=6.201 list send id=81021 add=true via=details`，`t=6.702 list done ... in_list=true ms=501`，`list row ... op=insert row=7 items=27`。按鈕 `add` → `busy` → `remove` | 按鈕從「加入我的清單」變成「移除」，提示「Enter：移除」 |
| 詳細頁移除 | `Esc` 關閉，再開同一部，`Tab`、`Enter` | 重新開啟時是 `button=remove`。`t=12.401 list send ... add=false`，`t=12.903 list done ... in_list=false ms=502`，`op=remove row=7 items=26` | — |
| 卡片加入 | 滑鼠停在 81065 展開卡片，`Tab` 2 次、`Enter` | `t=7.400 list send id=81065 add=true via=card`，`t=7.903 list done ... ms=502`，`op=insert row=7 items=27`。`button=remove focus=mylist` | 卡片的我的清單按鈕是勾，有淺色焦點圈，卡片沒有收回 |
| 卡片移除 | 同一張卡片再按 `Enter` | `t=10.001 list send id=81065 add=false via=card`，`t=10.503 list done ... ms=501`，`op=remove row=7 items=26`。`button=add` | — |
| 清單原本是空的 | 設定檔 #3（兒童），開 82100 的詳細頁，`Tab`、`Enter`，`Esc`，下 2 次 | `t=5.802 list send id=82100 add=true`，`t=6.303 list done ... ms=501`，`list row ... op=add row=2 items=1` | 首頁第 3 排是「我的清單」，計數 `#2 1/1`，有這 1 部片 |
| 播放鍵的預設焦點框 | 開詳細頁後不按鍵 | `mylist details id=81021 button=add focus=play` | 「播放」有淺色焦點框，「加入我的清單」沒有。提示「Tab：換按鈕　Enter：播放」 |
| 不寫檔 | 同樣的導覽、不操作清單的對照執行（n） | 加入與移除的 2 次執行（d、c）和 n 的檔案清單相同（不含 GPU 驅動快取與海報）。e 只差 `home.json` 的設定檔目錄名稱。沒有清單狀態的檔 | — |
| log | 5 次執行 | 結束碼都是 0，`panic` 0 行 | — |

- 從 `list send` 到排更新（`list row`）都是約 0.50 秒（501～502 ms），在 2 秒內。
- 按鈕只用中性色，沒有服務的名稱與品牌色。
- Disney+ 與 Netflix 真實目錄沒有按鈕（驗收 4），引用 platform 報告的單元測試與 Disney+ 假資料卡片的 log，qa 沒有重做。

## 原始資料

- qa scratchpad 的 `myl/run.sh` 與各次的 log、檔案清單（本機，沒有 commit）。

## v0.5.0-rc.1 重測

- **版本：** v0.5.0-rc.1（`0121c5a4`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `af6eb69ae0a11b30`）
- **判定：** PASS（不用帳號的範圍。REQ-UX-007 的選做真實帳號項目另記）
- **日期：** 2026-12-17 23:37～23:53
- **執行環境：** 每次執行用新的暫時 `HOME` 與 4 個 `XDG_*`。主 tree 的 `tools/headless.sh`。`browse --fake tests/fixtures/browse`（取自 `0121c5a4`）。`OMNIPLAY_NO_AUDIO=1`，`NFVIEW_UI_LAYOUT=1`。按鈕只用按鍵操作。腳本照 platform 報告的 d、c、e、n，最後加 `key=q`。負載 load1 在 5.63～61.77 之間

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| 1. 詳細頁加入 | PASS | d：`t=6.201 list send id=81021 add=true via=details`，`t=6.701 list done ... in_list=true ms=500`，`list row tab=home service=netflix id=81021 op=insert row=7 items=27`。按鈕 `add` → `busy` → `remove` |
| 1. 詳細頁移除 | PASS | d：再開同一部是 `button=remove`。`t=12.400 list send id=81021 add=false`，`t=12.901 list done ... in_list=false ms=500`，`op=remove row=7 items=26`。按鈕變回 `add` |
| 1. 卡片加入 | PASS | c：`t=7.401 list send id=81065 add=true via=card`，`t=7.903 list done ... ms=501`，`op=insert row=7 items=27`，`button=remove focus=mylist`，卡片沒有收回 |
| 1. 卡片移除 | PASS | c：同一張卡片再按 `Enter`：`t=10.000 list send id=81065 add=false via=card`，`t=10.501 list done ... ms=500`，`op=remove row=7 items=26`，`button=add` |
| 2. 截圖與按鍵 | PASS | 詳細頁：「播放」與「移除」，「移除」有淺色焦點框，提示「Tab：換按鈕　Enter：移除　Esc：關閉」。卡片：我的清單鈕是勾，有焦點圈。只用中性色，沒有服務名稱與品牌色。只用 `key=tab` 與 `key=enter` |
| 3. 清單原本是空的 | PASS | e（設定檔 #3）：`t=5.801 list send id=82100 add=true`，`t=6.301 list done ... ms=500`，`list row ... id=82100 op=add row=2 items=1`。截圖首頁第 3 排是「我的清單」，計數 `#2 1/1` |
| 4. 不支援的服務 | PASS | 引用 rc 的 `cargo test`（`docs/releases/v0.5.0-rc.1.log`）：`browse_home::tests::list_unsupported_no_button`、`list_row_comes_and_goes`、`list_add_and_remove`、`list_failure_keeps_button`、`browse_details::tests::list_button_keys` 都是 ok。Disney+ 假資料的卡片：`mylist card id=entity-... button=none`，`layout card ... play=… info=…`，沒有 `mylist=` |
| 5. 不寫檔 | PASS | d、c 與 n 的檔案清單相同（不含 GPU 驅動快取與海報），各 106 個檔。e 只差 `home.json` 的設定檔目錄名稱。`cfg/` 只有 `omniplay/fake/services.json` 與 `pulse/cookie` |
| 6. test、clippy | PASS | 引用 rc log：lib `811 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 24 passed |
| log | PASS | 5 次執行（myd、myc、mye、myn、myu）結束碼都是 0。`panic`、`error`、`warn` 0 行 |

- 從 `list send` 到 `list row` 都是 500～502 ms，在 2 秒內。
- platform 的報告中，每次執行由 `timeout` 結束（結束碼 124）。這次腳本加 `key=q`，結束碼都是 0。
- 帳號實測，qa 另做：REQ-UX-007 的選做項目（真實帳號加入與移除），要等 Netflix 寫入的任務。

## v0.5.0-rc.2

- **版本：** v0.5.0-rc.2（`a5726faa`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `06c2093d36dfa860`）
- **判定：** 引用 v0.5.0-rc.1 的結果（上一節）。
- **日期：** 2026-12-18
- **理由：** rc.1 到 rc.2 只多 1 個 commit `a5726faa`（DEF-NAVBAR-HIGHLIGHT）。它只改 `src/browse.rs`（1 行）與 `src/browse_home.rs`（詳細頁的導覽列反白）。本任務的驗收不含導覽列反白，所以沒有重跑。
- **rc.2 的 `cargo test`：** `docs/releases/v0.5.0-rc.2.log`，lib `812 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 24 passed。

## v0.5.0-rc.3

- **版本：** v0.5.0-rc.3（`d5867fa3`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `d65df4a29211b955`）
- **判定：** 引用上一節 v0.5.0-rc.2 的結果。
- **日期：** 2026-12-18
- **理由：** rc.2 到 rc.3 只多 1 個 commit `d5867fa3`（DEF-BACK-SHRINK）。它只改 `src/ui.rs`（視窗最大化時不拖動）與 `docs/usage.md`（1 行）。照 `handoff/RC-v0.5.0-pm.md` 第 12 節，沒有重跑。
- **rc.3 的 `cargo test`：** `docs/releases/v0.5.0-rc.3.log`，lib `813 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 24 passed。
