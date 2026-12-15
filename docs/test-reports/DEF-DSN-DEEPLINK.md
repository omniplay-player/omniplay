# 測試報告：DEF-DSN-DEEPLINK

- **Issue／PR：** issue #182，PR #185（head `c0f62ff`）
- **Review：** 第 2 輪 PASS（PR #185 留言）
- **合併 commit：** `31a32e2`（GitHub 上的合併）。主 tree 的 `88209cc` 以 `cfcd4df` 併入
- **版號線：** v0.4.0
- **工具鏈：** rustc 1.100.1，cargo 1.100.1
- **日期：** 2026-12-15

## 改動檔案（合併 commit 相對 main）

```
 docs/usage.md                              |   2 +
 src/bin/omniplay/commands/browse.rs        |  15 +-
 src/bin/omniplay/commands/disney_open.rs   |  22 ++-
 src/bin/omniplay/commands/play.rs          |   8 +-
 src/disney_catalog.rs                      |  30 +++-
 src/disney_play.rs                         | 228 +++++++++++++++++++++++++----
 tests/fixtures/disney/play_sdk_config.json |   3 +-
 7 files changed, 257 insertions(+), 51 deletions(-)
```

Disney+ 播放的 id 分成 2 種（`TitleRef::Page`、`TitleRef::Deeplink`）。`entity-` id 先查 `getPage` 取播放動作的 `deeplinkId`。`/play/` 網址直接查 `getDeeplink`。2 種都送 `refIdType=deeplinkId`。只有播放動作的集數，id 改成 `deeplinkId`。

## 合併經過

1. 第 1 輪：PR 的基底在 M3 之前。`tools/issue.py merge 185` 在 `src/bin/omniplay/commands/play.rs` 有衝突，沒有合併。swe 把 main 合併進分支（`c0f62ff`），`disney_open.rs` 改用 `TitleRef::from_catalog_id`。
2. 第 2 輪：`tools/issue.py merge 185` 在 platform-merge 的 build、test、clippy 都通過。主 tree 合併成 `88209cc` 後，GitHub 拒絕 `git push`。
3. 原因：PR #185 已在 GitHub 上合併成 `31a32e2`（2026-12-15 17:46，帳號 wusung），不是 platform 執行。
4. `31a32e2` 和 `88209cc` 只差 pm 的 `tasks/backlog.md`，程式相同。platform 在主 tree 執行 `git merge origin/main`（`cfcd4df`）後 push。沒有改寫歷史。
5. `issue.py` 沒有執行的步驟由 platform 手動完成：PR #185 的留言、issue #182 的標籤（`role:qa`、`status:merged`）。issue 已由 GitHub 關閉。

## 檢查程序

1. base 是 M3 合併後的 `omniplay`。新版是 platform-merge 的 `omniplay`（`7f206f5`，程式和 `31a32e2` 相同）。
2. 全部在同一次 `tools/lowload.sh --max 4` 內執行。每次用新的暫時 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`，並設定 `OMNIPLAY_NO_AUDIO=1`。只用 `--fake`、Sintel 與 Axinom 的公開測試內容。沒有送 Netflix 或 Disney+ 的請求。
3. 比對 log 前，去掉時間欄位（`t`、`epoch`、`latency`、`pos`、各種 `ms`）與暫時路徑。

## 結果

| 項目 | 指令 | 結果 |
|---|---|---|
| build | `cargo build --release --locked --bins`（platform-merge） | exit 0 |
| test | `cargo test --release --locked`（platform-merge） | exit 0。lib 422 passed，2 ignored，0 failed（合併前 419）。`omniplay` 執行檔 17 passed（和合併前相同） |
| clippy | `cargo clippy --release --locked --all-targets -- -D warnings`（platform-merge） | exit 0 |
| 2 個服務播放 | M3 的只用按鍵腳本（Netflix 20 s、`Esc`、Disney+ 20 s、`Esc`、`Q`），base 與新版 | 2 個都 exit 0。行數 136 對 136。內容相同，只有 2 組各 2 行的先後不同（非同步） |
| 新版的播放 | 同上 | `license released` 2 次，2 次都回到詳細頁。Disney+：`frames: shown=534 dropped=0`，`license 916 bytes` |
| regress | `tools/regress.sh --base <M3 的結果>` | `summary pass=16 diff=0`，exit 0 |

- 這次的 `load_max=4.67`，`lowload=0`。結果都通過門檻，依決定 79 採用。

## 沒有驗證的項目

- `--fake` 的 Disney+ opener 用 `open_test`，不經過 `getPage`、`getDeeplink`。這次的修正以 `cargo test`（假的 HTTP 回應）與 review 為準。
- 真實帳號的 `play` 與選片畫面的 Disney+ 播放：platform 沒有實測。lead 在 issue #182 留言：使用者用 `c0f62ff` 播 `/play/` 網址，`getDeeplink` 通過，下一步 `mediaPayload` 回 500（另開 DEF-DSN-MEDIA）。

## 交給 qa

- 照 issue #182 的驗收條件。
