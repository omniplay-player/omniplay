# nfview 與 nfplay 使用說明

本文件說明 main 目前已有的功能。專案有 2 個執行檔：

| 執行檔 | 用途 |
|---|---|
| `nfview` | 圖形播放器。播放、瀏覽目錄、查詢目錄。 |
| `nfplay` | 登入工具。也有舊版的命令列播放與測試指令。 |

文件中的服務名稱只用文字表示，不附商標或 logo。

## 1. 安裝與執行檔位置

### 1.1 需要的元件

- Google Chrome 的 Widevine CDM。程式讀取這個固定路徑：`/opt/google/chrome/WidevineCdm/_platform_specific/linux_x64/libwidevinecdm.so`。
- Rust 工具鏈（`cargo`）。只有自己建置時需要。

### 1.2 自己建置

1. 在 repo 根目錄執行 `cargo build --release`。
2. 確認產物在下列路徑：
   - `./target/release/nfview`
   - `./target/release/nfplay`

### 1.3 候選版（rc）

`tools/release.py rc` 出候選版時，把執行檔裝到 `~/.local/opt/nfplay/vX.Y.Z-rc.N/`。它也更新下列 2 個連結，讓連結指向最新的候選版：

- `~/.local/bin/nfview-rc`
- `~/.local/bin/nfplay-rc`

本文件的指令都寫成 `nfview` 與 `nfplay`。用候選版時，改用 `nfview-rc` 與 `nfplay-rc`。

### 1.4 程式使用的目錄

| 目錄 | 內容 |
|---|---|
| `~/.config/nfplay/` | 登入 cookie（`cookies.json`）與播放連線的資料。如果有設定 `XDG_CONFIG_HOME`，改用 `$XDG_CONFIG_HOME/nfplay/`。 |
| `~/.local/share/nfplay/cdm/` | CDM 的裝置資料。如果有設定 `XDG_DATA_HOME`，改用 `$XDG_DATA_HOME/nfplay/cdm/`。 |
| `~/.cache/nfview/posters/` | 海報快取。如果有設定 `XDG_CACHE_HOME`，改用 `$XDG_CACHE_HOME/nfview/posters/`。 |

注意：`~/.config/nfplay/` 的檔案有登入資料。不可把這個目錄的檔案傳給別人，也不可貼到 issue 或 log。

### 1.5 指令清單

執行 `nfview help` 列出 `nfview` 的指令。不加指令時，輸出相同。輸出如下：

```
usage: nfview <command>
  browse [--fake <dir>]  browse window: home, details, seasons, search (B3)
  catalog <home|details|seasons|episodes|search|continue> [args]  Netflix catalog (B1)
  play <id|url>  Netflix title in the window (G7-PLAY)
  test-audio [secs]  Sintel audio: CDM decrypt -> libav AAC -> cpal
  test-index <video|audio> [n]  Sintel seek index: sidx, Range download, tfdt check
  test-play [secs]  Sintel 1080p video + audio, synced to the audio clock
  test-poster <url|file>...  poster fetch, decode, disk and memory cache (B2)
  test-seek [script]  engine only (no window): seek, audio track switch, end of stream
  test-subs [lang]  Sintel WebVTT: parse and print cues
  test-subs-render <file|lang> [--at secs] [--from secs]  draw subtitles in a window
  test-video [secs]  Sintel 1080p: CDM decode -> wgpu window
```

`nfplay` 沒有 `--help`。不加指令或指令不正確時，`nfplay` 印出下列用法，結束碼是 1：

```
Error: usage: nfplay login | play <title-id|watch-url> [mpv-opt=value ...] | test-license | test-play [mpv-opt=value ...]
```

使用者常用的指令是 `nfplay login`、`nfview play`、`nfview browse`。名稱以 `test-` 開頭的指令用在開發測試，只播公開測試內容。

## 2. 登入

`nfview play` 與 `nfview browse` 用帳號的 cookie 連到服務。第一次使用前，先執行 `nfplay login` 存入 cookie。

`nfplay login` 不開瀏覽器，也不問帳號密碼。它要求使用者從 Chrome 複製 3 個 cookie 的值。

1. 在 Chrome 登入 `https://www.netflix.com`。
2. 打開 DevTools，選「Application」>「Cookies」>`https://www.netflix.com`。
3. 在終端機執行 `nfplay login`。
4. 在 `NetflixId:` 提示後貼上 `NetflixId` 的值，按 Enter。畫面不顯示輸入的內容。
5. 在 `SecureNetflixId:` 提示後貼上 `SecureNetflixId` 的值，按 Enter。
6. 在 `nfvdid (optional, Enter to skip):` 提示後貼上 `nfvdid` 的值。沒有這個值時，直接按 Enter。
7. 確認最後一行是 `OK: cookies accepted by netflix.com`。

結果：

- `nfplay login` 把 cookie 存到 `~/.config/nfplay/cookies.json`，檔案權限是 600。
- 存檔後，程式用這些 cookie 連一次服務網站，確認 cookie 有效。
- 如果 `NetflixId` 或 `SecureNetflixId` 是空的，程式不存檔，印出 `NetflixId and SecureNetflixId are required`。

如果 cookie 過期，再執行一次 `nfplay login`。

## 3. 播放

指令：

```
nfview play <id|url>
```

參數只有 1 個，可以用下列任一種：

- 影片 id，例如 `nfview play 80000000`。
- 有 `/watch/<id>` 的網址，例如 `nfview play https://www.netflix.com/watch/80000000`。

程式從網址取出 `/watch/` 後面的數字。參數數量不是 1 個時，程式印出 `usage: nfview play <id|url>`。

播放流程：

1. 程式讀取登入資料，連到服務網站。
2. 程式建立播放連線，取得影片資訊與播放授權（license）。
3. 程式開啟視窗播放。影片最高 1080p。
4. 影片播完時，視窗停在最後一格畫面。按播放鍵重播，或關閉視窗。

結束播放的方法：關閉視窗、按 `Q`、按 Ctrl-C，或送出 SIGTERM。每種方法都先歸還 license，再結束程式。

- 第 1 次按 Ctrl-C：程式停止播放，歸還 license，再結束。
- 第 2 次按 Ctrl-C：程式立刻結束，不等 license 歸還。只有程式卡住時才按第 2 次。

結束碼：

| 結束碼 | 意思 |
|---|---|
| 0 | 正常播完或關閉視窗 |
| 1 | 發生錯誤 |
| 130 | 用 Ctrl-C 或 SIGTERM 結束 |

## 4. 瀏覽

指令：

```
nfview browse [--fake <dir>]
```

不加參數時，程式用登入的帳號讀取目錄，開啟瀏覽視窗。瀏覽視窗有下列頁面：

- 首頁：多排片名，例如繼續觀看與各分類。
- 詳細頁：片名、簡介、年份、分級、「播放」按鈕。影集另有季與集的清單。
- 搜尋頁：輸入片名（中文或英文），程式自動搜尋。

在詳細頁按 Enter、按「播放」，或點一集，就在同一個視窗播放。開始播放前，畫面顯示「準備播放…」。這時按 Esc 取消。播放結束後，視窗回到詳細頁。

### 4.1 `--fake <dir>`

`--fake <dir>` 從 `<dir>` 的 JSON 檔讀取假目錄，不連到服務。每部片都播公開測試內容 Sintel。這個模式不需要登入。

repo 附的假目錄在 `tests/fixtures/browse`：

```
nfview browse --fake tests/fixtures/browse
```

### 4.2 其他參數

`nfview browse` 也接受下列參數。`nfview help` 沒有列出這些參數。

| 參數 | 用途 |
|---|---|
| `--cache-dir <dir>` | 海報快取改存到 `<dir>` |
| `--fake-delay-ms <n>` | 假目錄每次讀取前等 `<n>` 毫秒。必須和 `--fake` 一起用。 |
| `--fake-fail <op>:<from_s>:<to_s>` | 在指定時段讓假目錄的讀取失敗。`<op>` 可用 `home`、`row`、`details`、`seasons`、`episodes`、`search`、`continue`、`all`。必須和 `--fake` 一起用，可以重複。 |

### 4.3 `nfview catalog`

`nfview catalog` 不開視窗。它用登入的帳號讀取目錄，把結果印成文字。程式的用法字串如下：

```
usage: nfview catalog home [rows] [per_row] | details <id> | seasons <show_id> | episodes <season_id> [from] | search <term> [from] | continue | row <list_id> [from]
```

`nfview help` 沒有列出 `row` 子指令。程式支援這個子指令。

## 5. 字幕

播放開始時，程式選 `NFVIEW_SUB_LANG` 指定的字幕語言。如果沒有設定，程式選 `zh-Hant`（繁體中文）。

```
NFVIEW_SUB_LANG=en nfview play 80000000
```

- `nfview play` 與 `nfview browse` 只讀 `NFVIEW_SUB_LANG`。這 2 個指令沒有 `--sub-lang` 參數。
- `--sub-lang <lang>` 只有 `nfview test-play` 有。它的優先順序比 `NFVIEW_SUB_LANG` 高。
- `nfview browse --fake` 的測試內容不載入字幕。
- 播放中按 `C` 開啟或關閉字幕。按控制列的「字幕」按鈕，在選單中選語言。

## 6. 快捷鍵

### 6.1 播放畫面

| 按鍵 | 動作 |
|---|---|
| 空白鍵、`K` | 播放或暫停 |
| 左方向鍵、右方向鍵 | 往後或往前跳 10 秒 |
| 上方向鍵、下方向鍵 | 音量加或減 10% |
| `M` | 靜音或取消靜音 |
| `F` | 全螢幕或視窗模式 |
| `Esc` | 離開全螢幕；如果不是全螢幕，關閉選單 |
| `C` | 開啟或關閉字幕 |
| `Q` | 結束播放器 |

字幕選單或音軌選單開啟時，按鍵的動作不同：

| 按鍵 | 動作 |
|---|---|
| 上方向鍵、下方向鍵 | 在選單中上移或下移 |
| 空白鍵、Enter | 選擇目前的項目 |
| 左方向鍵、右方向鍵 | 沒有動作 |
| `Esc` | 關閉選單。全螢幕時，`Esc` 離開全螢幕。 |

在 `nfview browse` 的視窗中播放時，有 2 個按鍵不同：

| 按鍵 | 動作 |
|---|---|
| `Q` | 結束播放，回到詳細頁 |
| `Esc` | 不是全螢幕而且沒有開啟選單時，結束播放，回到詳細頁 |

### 6.2 瀏覽頁

| 按鍵 | 動作 |
|---|---|
| 方向鍵 | 移動焦點 |
| Enter | 開啟焦點所在的項目。在詳細頁開始播放。 |
| `Esc` | 回到上一頁 |
| `/` | 在首頁開啟搜尋頁 |
| `Q` | 結束程式 |

- 在搜尋頁的輸入框輸入文字時，左方向鍵、右方向鍵、`/`、`Q` 只作用在輸入框。
- 滑鼠滾輪也可以移動焦點。

## 7. 錯誤訊息與處理

畫面與終端機的訊息如下。訊息文字從程式字串複製。

### 7.1 播放名額已滿（E123）

訊息：

```
同時播放的名額已滿（E123），無法播放。請停止其他裝置上的播放，等 2 分鐘後再重新播放。
```

原因：帳號同時播放的數量已達上限。

處理：

1. 停止其他裝置與瀏覽器上的播放。
2. 關閉播放器視窗。
3. 等 2 分鐘。
4. 再執行一次播放指令。

### 7.2 需要登入

| 訊息 | 處理 |
|---|---|
| `需要登入：找不到 Netflix 登入資料。請先執行 nfplay login，再重新播放。` | 執行 `nfplay login`，再播放一次。 |
| `無法連線到 Netflix，或登入已失效。請檢查網路；仍然失敗時，執行 nfplay login 重新登入。` | 檢查網路。如果網路正常，執行 `nfplay login`。 |
| `無法取得播放授權，無法播放。請確認已登入（nfplay login）並檢查網路，關閉視窗後重新播放。` | 檢查網路。執行 `nfplay login`，再播放一次。 |

`nfview browse` 與 `nfview catalog` 找不到登入資料時，印出英文錯誤。錯誤以 `read` 開頭，結尾有 ``(run `nfplay login`)``。這時執行 `nfplay login`。

### 7.3 網路中斷

播放中網路中斷時，程式重試 3 次。3 次都失敗時，程式暫停播放，畫面顯示下列訊息：

```
網路中斷，按播放鍵重試
```

處理：

1. 檢查網路。
2. 網路恢復後，按空白鍵或播放鍵。程式從暫停的位置繼續播放。

開始播放前的網路錯誤：

| 訊息 | 處理 |
|---|---|
| `無法和 Netflix 建立播放連線。請檢查網路後重新播放。` | 檢查網路，再播放一次。 |
| `無法開始下載影片。請檢查網路後重新播放。` | 檢查網路，再播放一次。 |
| `取得播放授權逾時，無法播放。請檢查網路連線，關閉視窗後重新播放。` | 檢查網路。關閉視窗，再播放一次。 |

### 7.4 其他錯誤

| 訊息 | 處理 |
|---|---|
| `無法取得影片資訊。請確認影片 id 正確，並檢查網路後重新播放。` | 確認 id 或網址正確。檢查網路，再播放一次。 |
| `這部影片沒有可以播放的串流（需要 H.264 影片與 AAC 音訊）。` | 這部影片不能播放。選別部影片。 |

在 `nfview browse` 中，播放錯誤的訊息前面加上 `無法播放：`。目錄讀取失敗時，畫面顯示 `載入失敗：` 與「重試」按鈕。按「重試」再讀一次。

## 8. 播放名額注意事項

- 同一個帳號同一時間只播一部。
- 正常結束時，程式歸還 license，名額立刻空出。正常結束包括播完、關閉視窗、按 `Q`、按 1 次 Ctrl-C、SIGTERM。
- 不可用 `kill -9` 結束程式。程式來不及歸還 license，名額會一直占用。這時要等伺服器逾時，名額才會空出。等待期間播放會出現 E123。
- 第 2 次按 Ctrl-C 也不等 license 歸還，結果和 `kill -9` 相同。

## 9. 開發者

下列環境變數用在測試，一般使用不需要設定：

| 環境變數 | 用途 |
|---|---|
| `NFVIEW_NO_AUDIO=1` | 不輸出聲音，用系統時鐘播放 |
| `NFVIEW_UI_SCRIPT` | 用腳本送出按鍵與操作，給自動測試用 |
| `NFVIEW_INJECT_NET_ERR=<start s>:<duration s>[:<scope>]` | 在指定時段讓網路請求失敗 |
| `NFVIEW_INJECT_DECODE_ERR=<fragment no.,...>` | 讓指定的 fragment 解碼失敗（`test-play`） |
| `NFVIEW_AUDIO_STATS=1` | 每秒印出 1 次音訊訊號強度 |

開發測試只用公開測試內容（Sintel）。開視窗的測試指令要加 `tools/headless.sh` 字首，例如 `tools/headless.sh ./target/release/nfview test-play 20`。
