# pm：UX-OBS-2 的記錄怎麼用（2026-12-17）

**來源：** qa 觀察記錄 `docs/qa/UX-OBS-2.md`（3017fdd）。規則：REQ-UX-052（和網頁版不同就算缺陷）。例外只能由使用者指定。

## 1. pm 判定

- UX-OBS-2 判 Done。觀察任務，沒有程式。
- 第 4 項（季選單）、第 5 項（`pageId` 比較）記 **[不確定]**。要不要再觀察，由 lead 決定。

## 2. 依 lead 決定 110（a593da7）的處理

| 項 | 處理 |
|---|---|
| 9 電影播完 | 登錄 DEF-PLAY-END-MOVIE（0.5.0 目標任務）。電影播完停在播完畫面，有「返回瀏覽」。按「返回瀏覽」或 `Esc` 回到開始播放前的畫面。`docs/usage.md` 第 397 行一起改 |
| 9 推薦、預告、評分 | 不做（決定 110）。UX-POSTPLAY（片尾推薦）沒有剩下的範圍，pm 改成「取消」，0.5.0 目標任務改列 DEF-PLAY-END-MOVIE |
| 2 方向鍵 | 保留方向鍵移動焦點（REQ-UX-002）。不登錄任務 |
| 8 寬視窗的頂端列 | 維持「我的清單」。「看過的預告」從 REQ-UX-062 拿掉（sa 正在改 `docs/requirements/ux-flow.md`）。UX-NAV-MY 只做清單頁 |
| 4 季選單、5 pageId | 記 [不確定]，不重跑。UX-NOTIFY 維持條件式 |
| 3 片尾倒數 | sa 和 DEF-UX-NEXT-TRANSITION 的 REQ 比對。有不同時 pm 另外登錄 |
| 6、7 | UX-CARD-ART 的資料。UX-CARD-ART 維持條件式 |

## 3. 排序

swe 的順序：DEF-DSN-PROGRESS-400、DEF-PLAY-END-MOVIE，然後照 backlog 原來的順序。

## 4. sa 比對片尾倒數後的判定（`handoff/UX-OBS-2-sa.md`）

1. 下一集的開始位置（網頁版第 32 秒）：登錄 DEF-NEXT-START-POS，版本「條件式」。lead 先確認資料來源（片頭位置或觀看進度）。有來源時 sa 寫 REQ，pm 排版號。只能靠帳號觀察時，排在下一次 Netflix 觀察順便取得，不另發租約。
2. 倒數的出現時間：不另外觀察。下一次 Netflix 觀察時，qa 順便記錄同一集的服務片尾位置。結果寫在 DEF-NEXT-START-POS。
