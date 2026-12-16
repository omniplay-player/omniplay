# USER-UX-DIRECTPLAY：點卡片到播放、離開、換集的流程照網頁版（pm，2026-12-16 修正）

**來源：** coordinator 轉達使用者需求，之後更正 2 次。使用者原話：「不是我要想，而是要完整抄 netflix」。

**更正：** 本檔第 1 版寫「點 1 次就播放、離開回到選片畫面，以使用者指定為準」。那是 coordinator 第 1 則的轉述，不是使用者的指定。第 1 版作廢，以本版為準。

## 1. 需求

- 點卡片、播放、離開播放、換集的整段流程，完全照服務網頁版的實際行為。
- 實際行為以觀察記錄為準，不以 coordinator、lead 或 pm 的描述為準。
- REQ-UX-052 適用：和網頁版不同就算缺陷。
- 品牌界線不變（REQ-UX-050、REQ-BRW-072）。

## 2. 做法

1. **觀察：** 併入 UX-OBS-1（qa 用測試瀏覽器觀察網頁版，lead 安排 Netflix 租約）。新增第 2 節「流程」，逐步記錄下列項目：
   - 點各種排（一般排、繼續觀看、我的清單、排行）的卡片，畫面的反應：開資訊視窗、直接播放，或其他。
   - 資訊視窗的內容：播放鈕、選集、其他按鈕。從資訊視窗開始播放的方法。
   - 鍵盤：焦點在卡片上時，`Enter` 與其他按鍵的反應。
   - 影集從哪一集開始播放：有進度、沒有進度。
   - 離開播放（返回按鈕、`Esc`、播完）後回到哪裡：選片畫面、資訊視窗，捲動位置與焦點是否不變。
   - 播放中換集的方法：選集選單的位置、換季、換集時畫面的轉場。
   - 播完自動下一集時的轉場，最後一集播完回到哪裡。
2. **REQ：** sa 依 UX-OBS-1 的記錄改 REQ。觀察前不改 REQ 的行為內容。
3. **實作：** 任務 UX-PLAYFLOW（0.5.0），依記錄與 REQ 修改流程。

## 3. 任務與版本

| 任務 | 版本 | 內容 | 依賴 |
|---|---|---|---|
| UX-OBS-1 | —（觀察） | qa 觀察網頁版。第 1 節是滾輪（lead 已定）。第 2 節是本檔的流程 | Netflix 租約 |
| UX-PLAYFLOW | 0.5.0 | 照 UX-OBS-1 的記錄與 sa 的 REQ，改點卡片、播放、離開、換集的流程 | UX-OBS-1、UX-HOME、UX-DETAILS、DEF-DSN-SHOWKIND、DEF-UX-NEXT-TRANSITION |
| DEF-UX-NEXT-TRANSITION | 0.4.0 | 決定 88：換集時不畫詳細頁與選集清單 | 沒有 |

- UX-PLAYFLOW 取代本檔第 1 版的 UX-DIRECTPLAY，也取代 lead 評估建議的 UX-CLICKPLAY。lead 評估的程式重用方式仍可參考（`wt/lead-build/ux-clickplay-eval.md` 第 1 節）。
- UX-DETAILS 不重開，照原樣合併。
- UX-CARD 的「繼續觀看」點選行為，照 UX-OBS-1 的記錄，由 UX-PLAYFLOW 處理。
- DEF-UX-NEXT-TRANSITION 播完後回到哪裡，等 UX-OBS-1 的記錄。觀察前照決定 88 的範圍修轉場。

## 4. 排序（pm）

- UX-OBS-1：Netflix 租約空出時就做。qa 執行，不占 swe 名額。
- swe 的順序：DEF-DSN-SHOWKIND → DEF-SUB-MENU-SCROLL → DEF-BRW-HWHEEL → DEF-UX-NEXT-TRANSITION → TD-AV-TRACE → UX-PLAYFLOW → R-UXNAV → UX-CARD → UX-NAV。
- UX-PLAYFLOW 要等 UX-OBS-1 的記錄與 sa 的 REQ。沒有記錄時，名額先給下一個任務。

## 5. 請 sa

1. 8d6390d 依第 1 版的轉述改了 REQ-BRW-020、022、024 與 REQ-UX-004、010、023、033、034。把這些改動的行為內容改回「依 UX-OBS-1 的記錄」，等記錄出來再寫。
2. REQ-BRW-020、022 的里程碑寫 UX-PLAYFLOW。

## 6. lead

lead 已把整段流程排進 UX-OBS-1（`wt/lead-build/ux-obs-1b.md`）。R-UXNAV 只補資料來源。UX-PLAYFLOW 的範圍與拆法，由 lead 依觀察記錄決定。
