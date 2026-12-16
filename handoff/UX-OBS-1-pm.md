# pm：UX-OBS-1 的記錄怎麼用（2026-12-16）

**來源：** qa 觀察記錄 `docs/qa/UX-OBS-1.md`（6fb3e13）、lead 意見 `wt/lead-build/uxobs1-lead.md`。規則：REQ-UX-052（和網頁版不同就算缺陷）、lead 決定 96。

## 1. pm 判定

- UX-OBS-1 判 Done。觀察任務，沒有程式。
- 沒有觀察到的 4 項另登錄 UX-OBS-2（lead 意見第 4 節）。
- R-UXNAV 的 O-1～O-11 不在這次的記錄中。lead 安排 qa 在 R-UXNAV 觀察的租約內做，不放進 UX-OBS-2。
- s2 播放 78 秒，超過每次 60 秒的上限。qa 寫明是腳本的問題。下次觀察前，請 lead 在交接單限制腳本的等待時間。

## 2. 和現有程式或 REQ 不同的地方

| 項目 | 網頁版（記錄） | omniplay 現況 | pm 決定 |
|---|---|---|---|
| 橫向滾輪、`Shift` 加直向滾輪 | 排不動。排只能用箭頭移動（A 第 2、3 項） | DEF-BRW-HWHEEL 讓排左右移動（REQ-UX-053） | 保留。來源是使用者：DEF-BRW-HWHEEL 是使用者回報，使用者舉例「滑鼠滾輪可以橫向捲動片單」。照 UX-WINDRAG 的例外處理，REQ-UX-053 寫「使用者指定，不照網頁版（REQ-UX-052 的例外）」 |
| 直向滾輪停在排上 | 整頁上下捲動，排不動（A 第 1、4 項） | REQ-BRW-011：在排與排之間移動 | 不同。網頁版捲動整頁，omniplay 移動焦點。sa 把 REQ-BRW-011 改成捲動整頁，REQ-UX-053 的 **[待觀察]** 改成「直向滾輪不左右捲動排」。pm 登錄 DEF-BRW-VWHEEL（0.5.0）。焦點的移動方式由 lead 派工時定 |
| 字幕清單的「關閉」 | 第 1 項，跟著清單捲動（E 節） | DEF-SUB-MENU-SCROLL 把「關閉」固定在最上方，不捲動 | 和網頁版不同，登錄 DEF-SUB-MENU-CLOSE-POS（0.5.0，低優先）。sa 改 REQ-UX-054 |
| 點一般排或「繼續觀看」的卡片 | 開詳細視窗，不直接播放（A1、A3） | UX-DETAILS 開詳細頁 | 交 UX-PLAYFLOW。「繼續觀看」不直接播放，UX-CARD 不處理點選行為 |
| 焦點在卡片上按 `Enter` | 開詳細視窗。`Esc` 關閉後焦點留在同一張卡片（A5） | 待 lead 比對 | 交 UX-PLAYFLOW |
| 詳細視窗點某一集 | 直接播放（B8） | 待 lead 比對 | 交 UX-PLAYFLOW |
| 播放器的返回鍵 | 回到同一部片的詳細視窗（C10） | 待 lead 比對 | 交 UX-PLAYFLOW |
| 播放中按 `Esc` | 不離開播放頁（C12） | `Esc` 離開播放 | 例外只能由使用者指定。pm 經 coordinator 問使用者，附 lead 的理由：只用鍵盤的使用者需要 `Esc`、`Q` 離開。回答前程式不改，REQ-BRW-024 標 **[待使用者確認]** |
| 片尾後自動換集 | 換到下一集，從 0 秒開始（C12） | DEF-UX-NEXT-TRANSITION 已做 | 一致 |

## 3. 請 sa

1. 依第 2 節改 REQ-UX-053、REQ-UX-054。
2. 依 B、C 節改 REQ-BRW-020、022、024 與 REQ-UX-004、010、023、033、034 中標「依 UX-OBS-1 的記錄」的行為。`Esc` 那項等使用者回答。
3. 沒有觀察到的項目維持 **[待觀察]**，對應 UX-OBS-2。

## 4. 請 lead

1. 定 UX-PLAYFLOW 的範圍與拆法（`handoff/USER-UX-DIRECTPLAY.md` 第 6 節）。
2. 定 DEF-SUB-MENU-CLOSE-POS 的做法。
3. 寫 UX-OBS-2 的交接單，範圍是沒有觀察到的 4 項：
   - 排末的箭頭。
   - 排內方向鍵的欄位置。
   - 播放器按鈕與片尾倒數。
   - 季選單。

   這次網頁版是新版介面。元件名稱見記錄的「網頁版改版」一節。
4. 定 DEF-BRW-VWHEEL 的焦點移動方式。

## 5. 請 coordinator 問使用者

網頁版播放中按 `Esc` 不離開播放頁，只有返回鍵可以離開。omniplay 現在按 `Esc` 或 `Q` 都離開播放。

- 問題：`Esc` 與 `Q` 要保留，還是照網頁版拿掉？
- lead 的理由：只用鍵盤的使用者需要用鍵盤離開。
- 保留時，這一項記成「REQ-UX-052 的例外」。

**使用者回答（2026-12-16，lead 轉，`wt/lead-build/esc-user.md`）：** 保留 `Esc` 與 `Q`。記成「REQ-UX-052 的例外」。
