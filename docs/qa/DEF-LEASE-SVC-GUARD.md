# qa 報告：DEF-LEASE-SVC-GUARD

- **Issue：** #449（PR #450）
- **合併 commit：** `a25d367d`（0.8.0）
- **執行檔：** main `a25d367d` 用 `git archive` 取出後 build，32008856 bytes，和 platform 的報告相同。
- **日期：** 2026-12-22
- **方式：** issue #449 的驗收 1～7。`browse --fake` 9 次（第 2 輪的 t1 不算，見「其他」）。`tools/test_nflease.py` 1 次。
- **執行環境：** 每次用新的暫時 `HOME` 與 4 個 `XDG_*`。開視窗的指令加主 tree 的 `tools/headless.sh`。設 `OMNIPLAY_NO_AUDIO=1` 與 `NFVIEW_UI_LAYOUT=1`。假資料取自 `a25d367d` 的 `tests/fixtures/browse`。只用假資料與公開測試內容，沒有送服務的請求。
- **結束碼都是 0。** `panic`、`unknown action` 與 `script: bad` 都是 0 行。

## 結果：PASS

| 次 | `OMNIPLAY_PLAY_ONLY` | 片與操作 | log | `play request`、`license`、`manifest` 的行數 |
|---|---|---|---|---|
| g1 | `disney` | Netflix 假片「燈塔密碼 35」，按播放鍵 | `[play] refused service=netflix only=disney` | 0 |
| g2 | `netflix` | Disney+ 假片「預告測試 D+ 電影」，按播放鍵 | `[play] refused service=disney only=netflix` | 0 |
| g3 | `disney` | Disney+ 假片，按播放鍵 | `play request`、`play service=disney`、`license request` | 照常播放 |
| g4 | `netflix` | Netflix 假片，按播放鍵 | `play request id=95034003`、`play service=netflix`、`license request` | 照常播放 |
| g5 | 空字串 | Netflix 假片，按播放鍵 | 和 g4 相同 | 照常播放 |
| g6 | `foo` | Disney+ 假片，按播放鍵 | `[play] refused service=disney only=foo` | 0 |
| g7 | 沒有設 | Netflix 假片，按播放鍵 | 和 g4 相同 | 照常播放 |
| t1 | `disney` | Netflix 假片「鍵盤測試」，`Tab` 4 次到預告項目，`Enter` | `details focus=trailer`，`[play] refused service=netflix only=disney`，沒有 `trailer start` | 0 |
| t2 | `netflix` | Disney+ 假片，`Tab` 到預告項目，`Enter` | `details focus=trailer`，`[play] refused service=disney only=netflix` | 0 |

- g1 與 t1 的截圖：詳細頁下方顯示 1 行「無法播放：這次執行只允許播放 disney。」。詳細頁仍開著。

| 驗收條件 | 證據 | 結果 |
|---|---|---|
| 1. `nflease.py run` 設環境變數 | `tools/nflease.py` 第 484 行設 `OMNIPLAY_PLAY_ONLY`。用暫時的 `NF_LEASE_DIR` 執行 `tools/test_nflease.py`：`Ran 34 tests`，`OK` | PASS |
| 2. 其他服務的正片與預告都拒絕 | g1、g2、t1、t2 | PASS |
| 3. 租約的服務照常 | g3、g4 | PASS |
| 4. 沒有設或空字串 | g5、g7 | PASS |
| 5. 不認識的值拒絕所有播放 | g6 | PASS |
| 6. 單元測試 | 引用 `docs/test-reports/.merge-PR-450.log`：`playguard::tests` 4 個、`browse::tests::play_only_guard`、`trailer::tests::play_only_guard`、`browse_home::tests::billboard_play_only_guard`、`commands::play::tests::play_only_guard` 都是 ok。合計 `1089 passed; 0 failed`，另一組 `29 passed` | PASS |
| 7. nflease 的測試 | 同第 1 列 | PASS |
| 8. build、test、clippy、regress | 引用 platform 的報告：clippy `-D warnings` 通過，regress `summary pass=16 diff=0` | PASS |

## 其他

- CLI 的 `omniplay play` 拒絕只引用單元測試。qa 沒有對服務的 id 執行 `play`，以免檢查失效時真的播放。
- t1 第 1 次只按 3 次 `Tab`，焦點停在季選單，沒有按到預告項目。改成 4 次後結果如上表。
- 實際帳號：UX-TRAILER-DSN 的 Disney+ 實測用本版的執行檔與 `nflease.py run --service disney`。結果寫在 `docs/qa/UX-TRAILER-DSN.md`。
