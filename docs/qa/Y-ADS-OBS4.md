# qa 報告：Y-ADS-OBS4（網頁用戶端 f1.f38、f72、f79 的子欄位）

- **Issue：** #759（lead 決定 213 任務 1，`y-ads-req2.md`）
- **工具：** main `b09481f3` 的 `tools/sabr_req_fields.py`（#848，印出 f38、f72、f79 的子欄位樹）
- **瀏覽器：** lead 開的 CDP 9337（測試用的已登入設定檔），用完已歸還。
- **日期：** 2026-12-25
- **方法：** 和 `docs/qa/Y-ADS-OBS3.md` 相同。CDP 只讀 `videoplayback` POST 的請求內容，直接交給工具。回應只記欄位與影片 id。
- **記錄規則：** 只記欄位編號、型別、長度、數值。不記 cookie、token、`visitorData`、header 的值。沒有截圖。

## 1. 載入

| 影片 | 有沒有片頭廣告 | 請求數 | 正片開始 |
|---|---|---|---|
| `hSf_sSSortI` | 有，廣告 `cZDebplUiRU`（1 則） | 7 | 24.98 s |
| `LXb3EKWsInQ` | 這次沒有 | 7 | 3.19 s |

`hSf_sSSortI` 的請求：

| 請求 | 時間 | 回應的 media header |
|---|---|---|
| 1 | 1460 ms | 沒有（105 bytes） |
| 2 | 1483 ms | 廣告 `cZDebplUiRU` 的 251 與 397，各有 init（1811425 bytes）。頁面在 1504 ms 進入廣告（每 300 ms 取樣 1 次） |
| 3 | 6307 ms | 正片的 251 與 398（廣告中送出） |
| 4～7 | 24246 ms 起 | 正片的 251、398 |

## 2. 第 2 個請求的子欄位樹（`hSf_sSSortI`）

下面是工具的輸出，只留 f38、f72、f79。

```
f38 len len=91
  f1 len len=19
    f1 varint value=8
    f2 varint value=1
    f3 varint value=1080
    f4 varint value=1920
    f11 varint value=30
    f12 varint value=3174626
    f15 varint value=0
  f1 len len=19
    f1 varint value=4
    f2 varint value=1
    f3 varint value=1080
    f4 varint value=1920
    f11 varint value=30
    f12 varint value=2487968
    f15 varint value=0
  f1 len len=19
    f1 varint value=2
    f2 varint value=1
    f3 varint value=1080
    f4 varint value=1920
    f11 varint value=30
    f12 varint value=4332057
    f15 varint value=0
  f2 len len=6
    f1 varint value=1
    f2 varint value=2
    f6 varint value=0
  f2 len len=6
    f1 varint value=3
    f2 varint value=2
    f6 varint value=0
  f4 len len=6
    f1 varint value=249
    f1 varint value=350
  f5 varint value=3
f72 len len=14
  f1 varint value=0
  f2 varint value=1080
  f3 varint value=0
  f4 varint value=0
  f5 varint value=1080
  f6 varint value=0
f79 len len=18
  f1 len len=4
    f1 varint value=1
    f2 varint value=0
  f1 len len=4
    f1 varint value=2
    f2 varint value=0
  f1 len len=4
    f1 varint value=2
    f2 varint value=1
```

## 3. 和其他請求比較

### f38

- 結構在 2 部片都一樣：
  - 數個 f1，每個 19 bytes。
  - 2 個 f2，每個 6 bytes。
  - 1 個 f4（2 個數值 249、350）。
  - f5 = 3。
- `hSf_sSSortI` 的第 1、3～7 個請求：3 個 f1 的 f3/f4/f11 是 1440/2560/60。f12 依序是 13225677、13297983、5848260。只有第 2 個請求（回應是廣告）是 1080/1920/30。
- 第 3 個 f1（f1=2）在第 1 個請求只有 f11、f12 不同（60、5848260），f3/f4 已經是 1080/1920。
- `LXb3EKWsInQ`（91 → 70 bytes）：
  - 沒有 f1=8 的那 1 項，只有 f1=4（2160/3840/60，f12 26568143）與 f1=2（1080/1920/60，f12 5889664）。
  - f2、f4、f5 和 `hSf_sSSortI` 相同。
  - 7 個請求都相同。

### f72

- f2 與 f5 是同一個高度，其他 4 個都是 0。
- `hSf_sSSortI`：第 2 個請求是 1080，其他請求是 1440。`LXb3EKWsInQ` 都是 2160。

### f79

2 部片的 14 個請求都相同。f79 有 3 項 f1，內容如下：

| 項 | f1 | f2 |
|---|---|---|
| 1 | 1 | 0 |
| 2 | 2 | 0 |
| 3 | 2 | 1 |

## 4. 推論（沒有驗證）

- f38.f1 的 f1 是 2、4、8。推測是影片編碼的代號。f3、f4、f11 是這個編碼在這部片可以用的最大高、寬、fps。f12 可能是位元率的上限或估計。
  - 依據：數值跟著影片的最高畫質變（`hSf_sSSortI` 1440、`LXb3EKWsInQ` 2160）。`LXb3EKWsInQ` 的 itag 有 694～701，`hSf_sSSortI` 沒有。
  - 代號和編碼的對應還不知道。這次的資料不能分出哪個是 avc1、VP9、AV1。
- f38.f2 的 f1 是 1、3，f2 都是 2。推測是音訊編碼的代號與聲道數。
- f38.f4（249、350）與 f5（3）的意思不明。
- f72 推測是畫質上限的設定。廣告的請求是 1080，正片是影片的最高畫質。
- f79 每個請求都相同，和影片、廣告無關。

## 5. 給 lead 的重點

- 送出廣告的請求（第 2 個），f38 與 f72 的上限是 1080p30。其他請求是正片的最高畫質。
- f38 的編碼代號不能只靠這 2 部片判斷。要分出代號，可以加看 1 部只有 avc1 的片，或比較不同瀏覽器設定的結果。這要 lead 決定。
