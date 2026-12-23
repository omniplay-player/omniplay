# T3-P：Netflix 探測模式 `mfprobe --netflix`

任務 X1-WIN-T3P-PROBE，需求 REQ-XPL-033。只在 Windows 執行。

## 1. 指令

```
python -I tools/nflease.py run -- ./target/release/omniplay.exe mfprobe --netflix --title <id> --config <設定檔> --sl 2000|3000
omniplay.exe mfprobe --netflix --fake [秒數]
```

- 第 1 行送請求：讀 `/browse`、MSL 握手、manifest、**1 次** license 請求、播放 60 秒、release。需要 Netflix 租約。
- `--fake` 不送任何請求，不開視窗，不讀登入狀態。
- `Ctrl-C` 與 `CTRL_BREAK`：有 license 就先 release（最多等 8 秒），再結束，結束碼 0。還沒送 license 請求時不再送。
- 實測取得 license 後，在第 30～50 秒之間送 1 次 `CTRL_BREAK`（REQ-XPL-033 (5b)）。
- 登入狀態：`%APPDATA%\omniplay\netflix\cookies.json`。Windows 版的 `login` 指令還不支援。
- `--title`、`--config`、`--sl` 缺任何一個時不送請求。
- PlayReady 的 key message 類型不是 `LICENSE_REQUEST` 時（例如 `INDIVIDUALIZATION_REQUEST`），不送 license 請求，印出類型名稱後結束。
- `--sl`：key system 的等級。mfprobe 的公開測試內容在 `3000` 加聲音時失敗（`sl3000.md`）。

## 2. 設定檔

JSON。值全部照 X1-WIN-T1E 重做時記到的 PlayReady 紀錄，沒有預設值。缺任何一個就不送請求。

| 欄位 | 內容 |
|---|---|
| `drmType` | 只接受 `playready` |
| `drmVersion` | 正整數 |
| `profiles` | 字串陣列。路徑 B 支援而且 T1-E 記到的項目。要有 H.264 與 HE-AAC。名稱含 `hdr`、`-dv`、`-L5x` 時拒絕 |
| `esnPrefix` | ESN 的前 2 段加 `-`。網站給的字首和它不同時，不做握手 |
| `userAgent` | T1-E 的 Edge User-Agent。要含 `Windows NT` 與 `Edg/` |
| `browserName` | MSL query 的 `browsername`（T1-E 記網頁版請求的值） |
| `challenge` | `message`：送 EME 的 key message 原樣。`soap`：送 `PlayReadyKeyMessage` 裡面的請求。照 T1-E 記到的 `challengeBase64` 解開後的內容 |

## 3. 還沒有確認的事（實測前看）

- **[不確定]** `challenge` 的格式。選錯時 license 請求會失敗，而 REQ-XPL-033 不准重試。T1-E 要記下網頁版 `challengeBase64` 解開後是哪一種。
- **[不確定]** `browserName` 的值。T1-E 要記下網頁版 MSL 請求 query 的 `browsername`。
- **[不確定]** manifest 請求不帶 `challenge`（PlayReady 的 init data 要從 manifest 才知道）。伺服器不接受時，log 是 manifest 的錯誤，license 請求沒有送出。
- license 請求逾時時，伺服器可能已經發了 license，程式沒有 release 連結可送。

## 4. log

| 行 | 意思 |
|---|---|
| `[mfplay] challenge len=<n>` | 要送 license 請求了 |
| `[mfplay] license ok level=<SL>` | 伺服器發了 license（套用失敗時下一行是 `playback error`） |
| `[mfplay] license error code=<訊息>` | license 請求失敗。不重試 |
| `[mfplay] size=<寬>x<高>` | 播放 10 秒後的畫面大小 |
| `[mfplay] license released` | release 成功。失敗或沒有 release 連結時沒有這一行 |
| `[mfplay] CTRL_BREAK or Ctrl-C received` | 收到中斷 |
| `[mfplay] end` | 程式結束。在 release 之後 |

log 只有 challenge 與 license 的長度。錯誤訊息先去掉 URL query、ESN、cookie 與長的 token。
