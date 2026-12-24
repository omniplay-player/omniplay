# qa 報告：DEF-DSN-NOPLAYBACK

- **Issue：** #567（PR #573）
- **合併 commit：** `3fc0ce97`。pick 到 `release/v0.19.0`（`f78723d8`）。測試報告 `docs/test-reports/DEF-DSN-NOPLAYBACK.md`。
- **版本：** v0.19.0-rc.2（`c5a09d51`，`omniplay-rc`）試驗。不是正式驗收（`handoff/RC-v0.19.0-pm.md` 第 2 節第 3 點）。
- **日期：** 2026-12-24
- **試驗結果：** 不再出現 `[play] NoPlayback`。這次的片子因為另一個限制（`EXT-X-MAP` 超過上限）沒有播放成功。最終 rc 要再選 1 部片重驗。

## 方式

- 租約：RC0190-RC2-DSN（Disney+），2026-12-24。用 `tools/nflease.py run --service disney` 執行 5 次 `browse`，12:05 歸還。
- 設定檔：omniplay 的 Disney+ 是 #3。5 次的開頭都是 `profile service=disney #3 in use`，沒有設定檔選單。
- 首頁的前 20 排是 Netflix，Disney+ 的排從第 20 排開始。前 4 次只開詳細頁，找沒有進度的 Disney+ 片子。第 5 次用按鍵移到第 22 排第 2 張，`Enter` 開詳細頁，再按 `Enter` 播放。
- 第 5 次開到的片和前 1 次不同（首頁的排序改變）：影集 `entity-25405af5-…`，詳細頁 `progress=-`，`userState … progress=0`。播放第 1 季第 1 集（`resume=false`）。

## 結果

| 項目 | 結果 | 判定 |
|---|---|---|
| 從首頁卡片播放，不出現 `[play] NoPlayback` | `play request` 之後有 `entitlements: 3`、`playback kind=main`、主播放清單（14 種畫質、30 條音軌）。log 沒有 `NoPlayback` | PASS |
| 預設音軌的 log（browse 路徑） | `[disney] audio default lang=cmn-TW source=profile` | 參考 |
| 播放成功 | `play engine start failed (這部片的分段格式不支援（19 個 EXT-X-MAP，上限 16），已停止播放。)`。畫面顯示「無法播放：無法開始下載影片。請檢查網路後重新播放。」 | 不能判定 |
| browse 執行中重新登入後也能播 | 要使用者重新登入，留到最終 rc 由 lead 安排 | 未測 |

- 沒有送出 license 請求，log 沒有 license 與 `E123` 的行。沒有 `progress playback` 的行，帳號進度沒有改變。
- 5 次的 log 都沒有 `refresh` 的行，這段時間沒有換新 token（TD-DSN-REFRESH-LOG 沒有可以觀察的事件）。

## 其他

- 失敗的原因是 `EXT-X-MAP` 有 19 個，上限是 16。畫面的文字卻是「請檢查網路」，和原因不符。
- 最終 rc 重驗時，先在同一次執行中確認詳細頁的 id，再播放。
