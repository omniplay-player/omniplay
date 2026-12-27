# Y-SCROLL-MOMENTUM 驗收（#904，qa-p）

**qa-p：** PASS

- 版本：omniplay 0.24.0 (3fdce1f5)，主 tree 的 `./target/release/omniplay`
- 日期：2026-12-27
- 結論：驗收 6 通過。直向滾輪 1 格與 3 格的逐格 log，每個畫格都有位置更新。驗收 1 與 3 只通過 headless 可見的部分（直向滾輪、往下）。驗收 1～5 的單元測試本次未執行。另有 1 項觀察：滾輪落在設定檔切換後的重新載入期間，捲動被中斷。這個情況不在 PASS 的判定範圍內，是否算違反，請 lead 判斷（見下方「觀察」）。
- 未執行的條件：
  - 驗收 1～5 的單元測試（`cargo test`）：本次可用的指令清單沒有 cargo，未執行。CI 結果也沒有取到，`gh pr checks 907` 被 qa_guard 拒絕。
  - 驗收 2（觸控板與拖曳放開的初速、低於 200 px/s 不滑、2 s 內停下）：headless 沒有做觸控板或拖曳操作，未執行。
  - 驗收 4（兩端的回彈或柔和停下）：headless 沒有做到兩端的操作，未執行。
  - 驗收 5（拖曳門檻 6 px、拖曳後放開不開影片）：headless 沒有做拖曳，未執行。
  - 真實的滾輪、觸控板與觸控螢幕：要互動的 qa，未執行。
  - Netflix 失效列的 3 步流程：#904 的驗收條件沒有這一項，未執行。

## 驗收 1：從靜止轉 1 格與連續多格（headless 部分）

指令：

- `tools/headless.sh env NFVIEW_UI_LAYOUT=1 NFVIEW_UI_SCRIPT='5:wheel=-1;8:key=q' ./target/release/omniplay browse --fake tests/fixtures/browse`
- `tools/headless.sh env NFVIEW_UI_LAYOUT=1 NFVIEW_UI_SCRIPT='5:wheel=-3;9:key=q' ./target/release/omniplay browse --fake tests/fixtures/browse`

觀察：

- 1 格：`wheel dy=120 scroll=120`。pos 從 0.00 到 120.00，最後一行 `ms=377.62`，在 400 ms 內停下。
- 3 格：`wheel dy=120` 送 3 次，目標依序為 120、240、360。最後一行 `pos=360.00 target=360.00 ms=574.21`，在 1.5 s 內停下。總移動量 360，不少於 3 × 120。
- 結果：通過（只看位置與時間；單元測試本身未執行）。

## 驗收 3：速度只變小、相鄰畫格的速度變化（headless 部分）

從 1 格的 `[ui] scroll page` 行（23 行）計算：

- 速度峰值約 0.859 px/ms。之後逐格變小，最後到 0.002 px/ms，中途沒有增加。
- 加速段最大的加速度約 16300 px/s²（例如 0.469 → 0.744 px/ms，間隔 16.89 ms），低於 20000 px/s²。
- 結果：通過（只有單向直向滾輪，橫向撥動與拖曳未檢查）。

## 驗收 6：headless 逐格 log，每個畫格都有位置更新

- 1 格：`[ui] scroll page` 共 23 行，pos 從 0.00 到 120.00。相鄰行的間隔約 16～17 ms，第 1 段 19.96 ms，最後一段 22.6 ms。每行都有 pos，沒有缺畫格。
- 3 格：`[ui] scroll page` 共 36 行，pos 從 0.00 到 360.00。第 1 段間隔 7.08 ms，其餘約 15.3～18.3 ms。每行都有 pos，沒有缺畫格。
- 結果：通過。

## 附帶觀察

- 詳細頁的集數清單，直向滾輪 3 格：`[ui] scroll details` 行的 target 為 136，`ms=383.41` 時 pos 到 136.00。
- 滾輪落在設定檔切換後的重新載入期間（指令 `tools/headless.sh env NFVIEW_UI_LAYOUT=1 NFVIEW_UI_SCRIPT='2:key=p;2.5:key=enter;3:wheel=-1;8:key=q' ./target/release/omniplay browse --fake tests/fixtures/browse`）：
  - log：`t=2.502 profile service=netflix switch #1`，接著 `t=3.001 script wheel=-1`、`t=3.003 section=netflix profile changed: reload`、`wheel dy=120 scroll=0 top=0`。沒有 `[ui] scroll page` 行，捲動沒有開始。
  - 同一情況的另一次（`2:key=enter;3:wheel=-1;8:key=q`，設定檔尚未記住）：只有 1 行 `scroll page pos=0.00 target=120.00 ms=0.00`，之後 `t=3.014` 的首頁重新載入，之後到 5 秒退出都沒有 scroll 行，pos 留在 0.00。
  - 判讀：重新載入會把頁面捲回頂端，動畫被中斷，這在程式碼上可能是預期行為。但它違反「每個畫格都有位置更新」的字面要求。請 lead 判斷這是預期行為，還是要修。
- 選單開著時送 `wheel=-1`（指令 `tools/headless.sh env NFVIEW_UI_LAYOUT=1 NFVIEW_UI_SCRIPT='2:wheel=-1;6:key=q' ./target/release/omniplay browse --fake tests/fixtures/browse`），沒有 scroll 行。滾輪被設定檔選單接走，不計入驗收。

## 其他

- `NFVIEW_UI_LAYOUT=1` 放在 `env` 後面，是 #904 驗收 6 指定的設定。
- 本次只用上面列出的 omniplay 指令，沒有改程式、沒有 commit、沒有 push。
