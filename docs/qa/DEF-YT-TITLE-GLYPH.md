# DEF-YT-TITLE-GLYPH 驗收（issue #887，PR #890）

- **執行檔：** main `f10a126b` 的 release build。這個版本含 #890 的合併 `46135b7f`。對照組是 v0.21.1 的 Arch 版。
- **日期：** 2026-12-26
- **判定：** PASS。

## 1. 標題的 U+1F4A5 沒有方框

方式：

1. 複製 `tests/fixtures/browse` 到暫時目錄。
2. 把 `youtube-home.json` 第 1 張卡的標題改成 `Test Colors💥Sample 4K 120 FPS - Video`，其他資料不變。
3. 用主 tree 的 `tools/headless.sh` 執行 `browse --fake <暫時目錄>`。`HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME` 都用暫時目錄。
4. 選設定檔，切到 YouTube，用 `shot=` 存 omniplay 自己的畫面。

| 執行檔 | 切到 YouTube 後 4 s | 切到 YouTube 後 11 s |
|---|---|---|
| main `f10a126b` | 彩色的 💥，沒有方框 | 彩色的 💥，沒有方框 |
| v0.21.1（對照組） | － | 💥 的位置顯示方框 |

- 2 個執行檔用同一份資料與同一個 UI 腳本。
- 同一個畫面的中文標題（例如「把舊書桌改成工作台的過程，從拆解到上漆全部記錄下來」）在 2 個版本都正常。
- 截圖不進 repo。

## 2. 啟動時間與記憶體

方式：

1. 用同一份資料執行 `browse --fake`。在 3 s 選設定檔，7 s 切到 YouTube，28 s 結束。
2. main 與 v0.21.1 輪流各跑 3 次。
3. 記憶體量 2 種：
   - `tools/measure.sh '^<執行檔> browse' 24` 的 PSS。
   - 每秒讀 `/proc/<pid>/status` 的 `VmHWM`（RSS 的最大值）。
4. 啟動時間取 log 的 `page=home ready ms=`。
5. 本機負載：開始時 41.16，結束時 33.79。

| 執行 | `page=home ready ms` | YouTube 首頁回覆（腳本開始後） | VmHWM（kB） | PSS 平均／最大（MiB） |
|---|---|---|---|---|
| main 1 | 20 | 7.412 s | 181348 | 107／115 |
| v0.21.1 1 | 60 | 7.696 s | 163612 | 95／100 |
| main 2 | 37 | 7.904 s | 180084 | 105／113 |
| v0.21.1 2 | 52 | 8.449 s | 163236 | 93／98 |
| main 3 | 24 | 7.552 s | 180012 | 111／117 |
| v0.21.1 3 | 61 | 7.976 s | 163308 | 95／106 |

- RSS 最大值：main 平均 180481 kB，v0.21.1 平均 163385 kB，多 17096 kB（約 16.7 MiB）。
- PSS 平均：main 多 10～16 MiB。
- 2 種都在 50 MB 以下，不用通知 lead。
- 啟動到首頁的時間沒有變慢。main 是 20～37 ms，v0.21.1 是 52～61 ms。負載高，這個差距不當判定依據。

## 記錄範圍

只用公開的測試資料，不用真實帳號，不連任何服務。
