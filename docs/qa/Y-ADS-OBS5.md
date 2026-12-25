# qa 報告：Y-ADS-OBS5（少宣告格式時的 f38 與廣告）

- **Issue：** #759（lead 決定 214，`y-ads-obs5.md`）
- **工具：** main 的 `tools/sabr_req_fields.py`（#848）
- **瀏覽器：** lead 開的 CDP 9337（測試用的已登入設定檔），用完已歸還。
- **日期：** 2026-12-25
- **方法：** 和 `docs/qa/Y-ADS-OBS4.md` 相同。另外在載入前用 `Page.addScriptToEvaluateOnNewDocument` 少宣告格式：
  - `MediaSource.isTypeSupported` 對指定的類型回 `false`。
  - `HTMLMediaElement.canPlayType` 對指定的類型回空字串。
  - 只少宣告，沒有宣告瀏覽器沒有的能力。只用在 9337，CDP 連線關閉後就失效。
- **記錄規則：** 只記欄位編號、型別、長度、數值、影片 id、itag。不記 cookie、token、`visitorData`。沒有截圖。

## 1. 少宣告的確認

每次載入後，在頁面裡查 6 個類型。`isTypeSupported` 與 `canPlayType` 的結果相同：

| 類型 | 第 1 輪 | 第 2 輪 |
|---|---|---|
| `video/webm; codecs="vp9"` | 不支援 | 不支援 |
| `video/mp4; codecs="vp09.00.51.08"` | 不支援 | 不支援 |
| `audio/webm; codecs="opus"` | 不支援 | 不支援 |
| `video/mp4; codecs="av01.0.08M.08"` | 支援 | 不支援 |
| `video/mp4; codecs="avc1.4d401f"` | 支援 | 支援 |
| `audio/mp4; codecs="mp4a.40.2"` | 支援 | 支援 |

第 1 次載入時，少宣告的程式有語法錯誤，沒有生效。這次載入當作「照常宣告」的對照組（第 0 輪），結果列在第 4 節。

## 2. 載入次數

| 輪 | 載入 `hSf_sSSortI` 的次數 | 有片頭廣告 | 正片的格式 |
|---|---|---|---|
| 0（照常） | 1 | 1 次 | 398（AV1）、251（Opus） |
| 1 | 5 | 1 次（第 5 次） | 398（AV1）、140（AAC） |
| 2 | 8 | 1 次（第 8 次） | 298（avc1）、140（AAC） |

沒有廣告的載入，正片在 1.7～3.8 s 內開始。

## 3. 編碼代號

| f38 的項目 | 第 0 輪 | 第 1 輪 | 第 2 輪 | 結論 |
|---|---|---|---|---|
| f1（影片）的 f1 | 8、4、2 | 8、2 | 2 | 4 = VP9，8 = AV1，2 = avc1 |
| f2（音訊）的 f1 | 1、3 | 1 | 1 | 3 = Opus，1 = AAC（`mp4a`） |
| f4 | 249、350 | 249、350 | 249、350 | 不變 |
| f5 | 3 | 3 | 3 | 不變 |

f38 的長度：第 0 輪 91 bytes，第 1 輪 61～62 bytes，第 2 輪 41 bytes。

## 4. 每輪的結果

### 第 0 輪（照常宣告，對照組）

- 第 2 個請求的回應：廣告 `L1-esQcZKWE` 的 251 與 397。
- 第 2 則廣告 `dwBJAdJcZys`：250 與 397。
- 廣告播出 2 則，之後正片在 92.6 s 播出。
- f72 的 f2、f5：第 2 個請求是 720，第 1、4 個請求是 1440。

### 第 1 輪（少宣告 WebM、VP9、Opus）

第 2 個請求的 f38 與 f72：

```
f38 len len=61
  f1 len len=19
    f1 varint value=8
    f2 varint value=1
    f3 varint value=2160
    f4 varint value=3840
    f11 varint value=24
    f12 varint value=5581126
    f15 varint value=0
  f1 len len=18
    f1 varint value=2
    f2 varint value=1
    f3 varint value=1080
    f4 varint value=1920
    f11 varint value=24
    f12 varint value=1094148
    f15 varint value=0
  f2 len len=6
    f1 varint value=1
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
```

每個回應的 media header：

| 請求 | 回應的 media header |
|---|---|
| 1 | 沒有 |
| 2 | 廣告 `uY68cBHngPo`：397、140，各有 init |
| 3 | 廣告 `uY68cBHngPo`：140、397 |
| 4 | 正片：140、398，各有 init（廣告中送出） |
| 5 | 廣告 `uY68cBHngPo`：397 |
| 6 | 沒有回應內容 |
| 7、9、10 | 第 2 則廣告 `LzQ_UKCJPtY`：140、396 |
| 8、11 | 沒有 |
| 12、13 | 正片：398、140 |

- 廣告播出 2 則。第 1 則是 397（AV1）加 140，第 2 則是 396（AV1）加 140。
- 正片在 73.0 s 播出。
- 第 1 個請求的 f38：f1=8 是 1440/2560/60，f1=2 是 1080/1920/60。f72 在所有請求都是 1080。

### 第 2 輪（再少宣告 AV1）

第 2 個請求的 f38 與 f72：

```
f38 len len=41
  f1 len len=19
    f1 varint value=2
    f2 varint value=1
    f3 varint value=1080
    f4 varint value=1920
    f11 varint value=30
    f12 varint value=4334458
    f15 varint value=0
  f2 len len=6
    f1 varint value=1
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
```

每個回應的 media header：

| 請求 | 回應的 media header |
|---|---|
| 1 | 沒有 |
| 2 | 廣告 `pbRF_tDY-qw`：140、135，各有 init |
| 3、6、9、11 | 沒有 |
| 4 | 正片：140、298，各有 init（廣告中送出） |
| 5、7、8、10、12～18 | 廣告 `pbRF_tDY-qw`：135、140 |
| 19 | 沒有 |
| 20、21 | 正片：298、140 |

- 廣告播出 1 則：135（avc1）加 140（AAC）。
- 正片在 132.3 s 播出，格式是 298 加 140。
- 第 1 個請求的 f38 只有 f1=2（1080/1920/60）。f72 在所有請求都是 1080。

## 5. 其他欄位

- f79：3 輪都相同，和 OBS4 的內容一樣。
- 第 2 個請求的 f18、f19 是 1414、795，f59 是 1080。3 輪都一樣。
- 送出廣告的請求（第 2 個），f38 的 fps 不是 60：第 1 輪是 24，第 2 輪是 30。第 1 個請求是 60。

## 6. 給 lead 的重點

- 代號：影片 2 = avc1、4 = VP9、8 = AV1。音訊 1 = AAC、3 = Opus。
- 只宣告 avc1 與 AAC 時，服務照樣送片頭廣告。廣告的格式是 135（avc1）加 140（AAC），omniplay 都能解。
- 只宣告 avc1、AV1、AAC 時，廣告是 397 或 396（AV1）加 140（AAC）。
- 第 0 輪 1 次載入就有廣告。第 1 輪 5 次中有 1 次，第 2 輪 8 次中有 1 次。次數太少，不能判斷少宣告會不會讓廣告變少。
- f72 的數值在第 0 輪是 720 或 1440，第 1、2 輪都是 1080。它和 f38 的上限不一定相同。
