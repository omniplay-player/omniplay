# UX-RELOGIN-SKIP-TEXT 驗收紀錄（#1117，PR #1121）

- 執行檔：main `fd786ffd` 的 release build。
- 日期：2026-12-27。
- 執行者：qa。
- 方式：`tools/headless.sh <執行檔> browse --fake tests/fixtures/browse`，設 `NFVIEW_FAKE_AUTH_EXPIRED=netflix`。
- HOME、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME` 都用暫時的目錄。不用帳號，不用租約。
- 視窗是 1280×720。第 12 秒截 1 張假資料的畫面，看完就刪，不放進 repo。
- 結論：2 種情況都通過。

## 1. 結果

| 情況 | `fake/netflix/` 的內容 | 失效列第 1 行 | 結果 |
|---|---|---|---|
| 背景更新失敗 | 空的 | Netflix 登入已失效。背景更新失敗。 | 通過 |
| 登出後 | 只有空的 `cookies.json.lock` | Netflix 已登出。 | 通過 |

2 張畫面相同的部分：

- 第 2 行是「要再登入一次，才能看訂閱與推薦。」。
- 右邊有「重新登入」與「稍後」2 個按鈕。
- 「已登出」的畫面沒有「背景更新失敗」的文字。

## 2. 版面

2 次的 `NFVIEW_UI_LAYOUT` 行相同：

```
[ui] layout expired bars=netflix@48,96,1184,44,btn=1024,102,100,32 bg=303030ff edge=606060ff
```

2 次的 log 都有：

```
[browse] service=netflix fake auth expired (injected)
[browse] t=0.0xx login expired service=netflix part=start
```

2 次都是 exit 0。

## 3. 沒有實測的項目

- Apple TV：`browse --fake` 沒有 Apple TV 的假目錄，看不到失效列。pm 接受用程式核對與 CI 的測試判定。
- 條件 4、5（`cargo test` 與 CI）：pm 已用 `gh pr checks 1121` 確認。
