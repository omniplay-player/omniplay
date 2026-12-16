# USER-UX-DIRECTPLAY：點卡片直接播放（pm，2026-12-16）

**來源：** coordinator 轉達使用者新需求（比照服務網頁版）。

**需求：**
- 在選片畫面點影片卡片，點 1 次就開始播放，不經過詳細頁。
- 影集從上次看到的那集開始。沒有進度時從第 1 集開始。
- 離開播放（`Esc`、`Q`、返回按鈕）時，回到選片畫面，不回到詳細頁。
- 換集在播放畫面中用選集面板（UX-NEXT 的 REQ-UX-023）。

## 1. 和現有需求與任務的對照

| 項目 | 現有 | 受影響 | pm 決定 |
|---|---|---|---|
| 點海報開詳細頁 | REQ-BRW-020 | 選片畫面 | sa 改成「點卡片開始播放」。詳細頁改由「更多資訊」開啟（REQ-UX-004、006） |
| 播放結束或 `Esc` 回到詳細頁 | REQ-BRW-022、REQ-BRW-024、REQ-UX-010 | 播放結束的返回 | sa 改成回到選片畫面的原位置（捲動位置與焦點不變） |
| 繼續觀看從上次的位置播放 | REQ-BRW-023、REQ-UX-006 | 沒有 | 不變。本需求把同樣的規則擴到所有卡片 |
| 播放中的選集面板 | REQ-UX-023（UX-NEXT，Done） | 沒有 | 照用 |
| 換集時出現詳細頁與選集清單 | lead 決定 88 | DEF-UX-NEXT-TRANSITION | 這個缺陷之前沒有登錄。pm 現在登錄，0.4.0 |
| 詳細頁開在首頁上方 | REQ-UX-010（UX-DETAILS，review PASS） | 返回的目標 | UX-DETAILS 不重開，照原樣在 0.4.0 切線後合併。返回目標的修改放進新任務 UX-DIRECTPLAY |

## 2. 任務與版本

| 任務 | 版本 | 內容 | 依賴 |
|---|---|---|---|
| DEF-UX-NEXT-TRANSITION | 0.4.0 | 決定 88：換集時不畫詳細頁與選集清單，直接轉場到下一集 | 沒有 |
| UX-DIRECTPLAY | 0.5.0 | 點卡片直接播放；離開播放回到選片畫面的原位置；詳細頁只從「更多資訊」開啟 | UX-HOME、UX-DETAILS、DEF-UX-NEXT-TRANSITION |

UX-DIRECTPLAY 排 0.5.0 的理由：
- 它要改 UX-HOME 與 UX-DETAILS 的程式。這 2 個任務是 0.5.0，等 0.4.0 切線才合併。
- 0.4.0 已有 5 個 Disney+ 缺陷與 DSN-ACCT-1 在排隊。

## 3. 排序（pm）

1. DEF-DSN-SHOWKIND
2. DEF-SUB-MENU-SCROLL
3. DEF-BRW-HWHEEL
4. DEF-UX-NEXT-TRANSITION
5. TD-AV-TRACE
6. UX-DIRECTPLAY（可以用 UX-DETAILS 的分支當基底先開發）
7. R-UXNAV
8. UX-CARD
9. UX-NAV

UX-DIRECTPLAY 排在 UX-CARD 之前。理由：卡片的點選行為由 UX-DIRECTPLAY 決定，UX-CARD 照用。

## 4. 請 sa

1. 改 REQ-BRW-020、022、024 與 REQ-UX-010 的返回目標。
2. 新增 REQ：點卡片直接播放的規則（影集要播的集、沒有進度時第 1 集）。
3. 寫 DEF-UX-NEXT-TRANSITION 的驗收（決定 88 第 3 點）。

注意：使用者說「比照網頁版」，同時明確指定「點 1 次就播放」。網頁版一般卡片的點選行為和這個指定可能不同。這次以使用者的明確指定為準（REQ-UX-052 只用在沒有特別指定時）。

## 5. 請 lead

1. 評估 UX-DIRECTPLAY 的做法，以及和 UX-DETAILS 分支的關係。
2. DEF-UX-NEXT-TRANSITION 要不要先交 triage 確認觸發的分支（決定 88 寫「待確認實際觸發分支」）。
