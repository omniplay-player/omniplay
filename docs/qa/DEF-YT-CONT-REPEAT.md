# DEF-YT-CONT-REPEAT（#912）驗收

- 日期：2026-12-26
- 執行檔：main `006e1ac5` 的 release build（#919 合併後）
- 驗收 1、2、4 由 CI 與審查確認。qa 只做驗收 3 與決定 222 的播放檢查。

## 決定 222 播放檢查：PASS

`aqz-KE-bpKQ` 播 20 秒：

| 帳號 | 結束碼 | frames | media bytes | part 46 |
|---|---|---|---|---|
| 登入 | 0 | `shown=1038 dropped=79 (7.07%)` | 19574637 | 0 |
| 未登入 | 0 | `shown=1114 dropped=28 (2.45%)` | 24481034 | 0 |

測試時的負載約 24～28，丟格不算判定依據（決定 207 補充 2）。

## 驗收 3：PASS

做法：

1. 用真實 cookie 開 browse。
2. 點 YouTube 分頁。
3. 按 arrowdown、arrowright 進到格狀清單。
4. 每 0.4 秒按 1 次 arrowdown，按約 115 秒，捲到底。

結果：

1. 首頁第 1 頁：`youtube reply page=home cards=22 next=true`。
2. `youtube request page=home more=true` 送了 10 次。每次都有 1 個回應：

| 次 | cards | next |
|---|---|---|
| 1 | 20 | true |
| 2 | 22 | true |
| 3 | 18 | true |
| 4 | 18 | true |
| 5 | 21 | true |
| 6 | 21 | true |
| 7 | 18 | true |
| 8 | 23 | true |
| 9 | 20 | true |
| 10 | 19 | false |

3. 最後的版面：`layout youtube page=home items=222 ... end=1`。22 加 10 頁的 cards 合計也是 222。
4. log 沒有 `stop=same-token`，也沒有其他 `stop=` 行。續載在服務回 `next=false` 時結束。
5. 結束：`quit via=Q youtube`，結束碼 0。

### 沒有重複卡片的依據

log 沒有印出每張卡片的影片 id，不能逐張比對。下面 3 點表示沒有重複的頁：

- `/youtubei/v1/browse status=200` 有 11 次，和送出的請求數（1 加 10）相同。
- 11 個回應的 `reply renderers=` 內容都不同。例如 `listItemViewModel` 的數量依序是 226、154、162、146、150、159、158、140、164、158、145。
- 連續 2 頁都是 18 張卡片的第 3、4 次續載，第 3 次的 `listItemViewModel` 是 146，第 4 次是 150，是不同的回應。

同一個 token 送 2 次時，服務會回相同的頁，`reply renderers=` 也會相同。這次沒有這種情形。
