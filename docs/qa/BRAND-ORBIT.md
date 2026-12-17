# qa 報告：BRAND-ORBIT

- **Issue：** #315（PR #317）
- **合併 commit：** `f8a40df6`。執行檔：用 `git archive` 取出後 build，大小 31003984 bytes，和 platform 的報告相同。
- **日期：** 2026-12-17
- **方式：** REQ-CLI-065 (1)。用主 tree 的 `tools/headless.sh`，暫時的 `HOME` 與 4 個 XDG 變數，`OMNIPLAY_NO_AUDIO=1`，`NFVIEW_UI_LAYOUT=1`。`NFVIEW_UI_SCRIPT` 在第 3 秒按 `Q` 結束。只用假資料與 Sintel，不送服務的請求。
- **不在本報告：** REQ-CLI-066 (3) 桌面上的圖示，由使用者用 `omniplay-rc` 確認。qa 不截桌面的圖。

## 結果：PASS

| 指令 | 結束碼 | log |
|---|---|---|
| `browse --fake tests/fixtures/browse` | 0（3 秒） | `[ui] window app_id=omniplay icon=128x128` |
| `test-play 5` | 0（4 秒） | 同上 |
| `play --fake`（補充） | 0（4 秒） | 同上 |
| `test-video 5`（補充） | 0（8 秒） | 同上 |

- 128x128 是 REQ-CLI-064 的 1 種尺寸。`assets/icons/` 的 6 個 PNG：16、32、48、64、128、256，都是正方形（`identify`）。
- 4 次執行的 `panic` 都是 0 行。
- 不帶參數的 `omniplay` 會連到服務，這次沒有執行。

## 原始資料

- qa scratchpad 的 `brand/run.sh` 與各次的 log（本機，沒有 commit）。
