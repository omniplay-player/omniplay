# qa 報告：UX-DETAIL-FILL-NF

- **Issue：** #411（PR #412）
- **合併 commit：** `a0eef046`（0.7.0）。執行檔用 `git archive` 取出後 build。
- **日期：** 2026-12-21
- **方式：** lead 決定 136 第 3 點。用租約開 Netflix 詳細頁，用 `[catalog] details extra keys` 行確認 Falcor 的鍵名。不播放。
- **租約：** UX-DETAIL-FILL-NF（lead 發放，12:12～12:42）。用 `tools/nflease.py run` 開 `browse` 2 次，間隔 300 秒。12:24 歸還。
- **執行檔：** `a0eef046` 加 1 行 qa 的本機診斷（`promoVideo` 的形狀，只印型別與鍵名），沒有 commit。這行只用在 UX-TRAILER-BTN 的判斷，不影響本任務的解析。
- **執行環境：** 開視窗的指令加主 tree 的 `tools/headless.sh`。設 `OMNIPLAY_NO_AUDIO=1` 與 `NFVIEW_UI_LAYOUT=1`。不截圖。log 寫檔前過濾 token 類的行與 URL 參數。過濾掉的行數是 0。
- **使用者的程序：** 每次開始前看使用者 browse 的 log，在 Netflix 首頁，沒有播放。

## 結果：PASS

## Netflix 帳號實測

| 次 | 時間 | 開詳細頁的方法 | 片 | `label` |
|---|---|---|---|---|
| r1 | 12:17:20 | 首頁第 0 排卡片的資訊區 | 81167119（show） | yes |
| r2 | 12:23:03 | 搜尋片名 | 83162991（movie） | no |

2 次的 `maturity` 與 `delivery` 鍵完全相同：

```
maturity=rating,rating.board,rating.boardId,rating.maturityDescription,rating.maturityLevel,rating.ratingId,rating.reasons,rating.specificRatingReason,rating.value
delivery=has3D,has51Audio,hasAudioAssistive,hasAudioSpatial,hasDolbyAtmos,hasDolbyVision,hasHD,hasHDR,hasTextClosedCaptions,hasUltraHD,quality
```

| 決定 136 用的鍵 | 實際回應 | 判定 |
|---|---|---|
| `maturity` 的 `rating.reasons` | 有 | 鍵名相同 |
| `maturity` 的 `rating.specificRatingReason` | 有 | 鍵名相同 |
| `delivery.hasHD`、`delivery.hasUltraHD` | 有 | 鍵名相同 |
| `delivery.quality` | 有 | 鍵名相同 |
| `numSeasonsLabel` | show 有（`label=yes`），movie 沒有（`label=no`） | 鍵名相同。電影沒有季數文字，符合預期 |

畫面（`[ui] layout details`）：

| 次 | `line1` | `line2` | 其他 |
|---|---|---|---|
| r1 | `text,text,badge` | `badge,text` | `episode=yes`，進度 `0 分鐘/62 分鐘` |
| r2 | `text,text,badge` | `badge,text` | `episode=no`，進度 `0 分鐘/101 分鐘` |

- 第 1 行有 2 段文字加 1 個標記，第 2 行有 1 個標記加 1 段文字。Netflix 的片也有填值，不是空值。
- 只看 log 的元素種類，不截圖。所以畫面上的文字內容沒有逐字確認。
- 2 次的 `license`、`play request`、`E123`、`Quota`、`LEASE WARN`、`panic` 都是 0 行。

## 驗收條件

| 條件 | 結果 |
|---|---|
| 1、2、4（單元測試、診斷行只有鍵名、build、test、clippy、regress、PR check） | platform 已驗證，見 `docs/test-reports/UX-DETAIL-FILL-NF.md`。qa 看到的診斷行也只有鍵名與 yes／no，沒有值 |
| 3（假資料的詳細頁照舊） | platform 已比較 89202、89205 的 `[ui] layout details` 行，和 UX-DETAIL-FILL 合併時相同。qa 沒有重做 |
| 決定 136 第 3 點：用真實帳號確認鍵名 | PASS。5 組鍵名都和實作相同，不需要小修正 |

## 其他

- UX-DETAIL-FILL 的 REQ-UX-078 第 6 點（Netflix 的片也顯示第 1、2 行）有了 Netflix 的資料。上表 2 部片的 `line1`、`line2` 都有元素。
- 同一次的診斷：2 部片的 Falcor 回應都沒有 `promoVideo` 鍵。內容寫在 `docs/qa/UX-TRAILER-BTN.md`。

## v0.7.0-rc.1 確認

- **判定：** PASS
- **日期：** 2026-12-22 20:44～20:57（r1、r2、r3）
- **版本：** v0.7.0-rc.1（`db917099`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `31af36fd17610953`）
- **租約：** `RC-v0.7.0`（lead 發，到 21:39）。qa 在 21:05 歸還。
- **執行方式：** `tools/nflease.py run -- tools/headless.sh omniplay-rc browse`（主 tree 的工具）。設 `OMNIPLAY_NO_AUDIO=1` 與 `NFVIEW_UI_LAYOUT=1`。視窗 1280x720。
- **開詳細頁：** 搜尋片名，按 `Enter` 2 次。背景的檢查程式在每次 `Enter` 前讀 log 的頁面與焦點，不符就結束 omniplay。這次沒有結束。
- **log：** 寫檔前過濾 `eyJ`、`Bearer` 與 URL 參數。只在 qa scratchpad，不進 repo。

| 次 | 片 | `maturity` 與 `delivery` 的鍵 | `label` | `line1` | `line2` | 進度 |
|---|---|---|---|---|---|---|
| r1 | 83162991（movie） | 和上方相同 | `no` | `text,text,badge` | `badge,text` | `0 分鐘/101 分鐘` |
| r2 | 81642096（show） | 和上方相同 | `yes` | `text,text,badge` | `badge,text` | `22 分鐘/23 分鐘` |
| r3 | 81697769（show） | 和上方相同 | `yes` | `text,text,badge` | `badge,text` | `0 分鐘/66 分鐘` |

- 3 次的 `[catalog] details extra keys` 各 1 行，`maturity` 與 `delivery` 的鍵和 main 的實測（上方）完全相同。
- 3 次的右欄都有資料：r1 `right=演員,類型,電影性質`，r2、r3 `right=演員,類型,節目性質`。
- license 0 次，E123 0 行。
