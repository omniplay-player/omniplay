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

## v0.5.0-rc.1 重測

- **版本：** v0.5.0-rc.1（`0121c5a4`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `af6eb69ae0a11b30`）
- **判定：** PASS（不用帳號的範圍。REQ-CLI-066 (3) 由使用者確認）
- **日期：** 2026-12-18 00:00～00:01
- **執行環境：** REQ-CLI-065 (1)。主 tree 的 `tools/headless.sh`，每次新的暫時 `HOME` 與 3 個 XDG 變數，`OMNIPLAY_NO_AUDIO=1`。`NFVIEW_UI_LAYOUT=1`，`NFVIEW_UI_SCRIPT` 在第 3 秒按 `Q`。假資料 `tests/fixtures/browse`（取自 `0121c5a4`）與 Sintel。負載 load average 7～20（16 核）。
- **不在本節：** REQ-CLI-066 (3) 桌面上的圖示，由使用者用 `omniplay-rc` 確認。沒有截桌面的圖。

| 驗收項目 | 判定 | 證據 |
|---|---|---|
| REQ-CLI-065 (1) `browse --fake tests/fixtures/browse` | PASS | 結束碼 0。`[ui] window app_id=omniplay icon=128x128` |
| REQ-CLI-065 (1) `test-play 5` | PASS | 結束碼 0。同上 |
| `play --fake`（補充） | PASS | 結束碼 0。同上 |
| `test-video 5`（補充） | PASS | 結束碼 0。同上 |
| REQ-CLI-064 (1) 6 個 PNG | PASS | `0121c5a4` 的 `assets/icons/`：`identify` 是 16x16、32x32、48x48、64x64、128x128、256x256。`file` 都是 `color RGBA, non-interlaced` |
| REQ-CLI-064 (2) 重新產生 | PASS | 用 `git archive 0121c5a4` 取出 `tools/brand_icons.sh`、`docs/brand/orbit/blue`、`assets/icons` 到暫時目錄，執行 `tools/brand_icons.sh`。6 個檔的 sha256 和執行前相同（`diff` 沒有差異） |
| REQ-CLI-064 (3) 相依套件 | PASS | 合併 commit `f8a40df6` 對第 1 個父 commit 的 `Cargo.toml`、`Cargo.lock` 沒有差異 |
| log | PASS | 4 次執行，`panic` 0 行 |

- 不帶參數的 `omniplay` 會連到服務，這次沒有執行。
- REQ-CLI-066 (1)、(2)（`desktop-file-validate`、`tools/test_release.py` 安裝 2 次）這次沒有重做。

## v0.5.0-rc.2

- **版本：** v0.5.0-rc.2（`a5726faa`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `06c2093d36dfa860`）
- **判定：** 引用 v0.5.0-rc.1 的結果（上一節）。
- **日期：** 2026-12-18
- **理由：** rc.1 到 rc.2 只多 1 個 commit `a5726faa`（DEF-NAVBAR-HIGHLIGHT）。它只改 `src/browse.rs`（1 行）與 `src/browse_home.rs`（詳細頁的導覽列反白）。本任務的驗收不含導覽列反白，所以沒有重跑。
- **rc.2 的 `cargo test`：** `docs/releases/v0.5.0-rc.2.log`，lib `812 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 24 passed。

## v0.5.0-rc.3

- **版本：** v0.5.0-rc.3（`d5867fa3`）
- **執行檔：** `~/.local/bin/omniplay-rc`（sha256 開頭 `d65df4a29211b955`）
- **判定：** 引用上一節 v0.5.0-rc.2 的結果。
- **日期：** 2026-12-18
- **理由：** rc.2 到 rc.3 只多 1 個 commit `d5867fa3`（DEF-BACK-SHRINK）。它只改 `src/ui.rs`（視窗最大化時不拖動）與 `docs/usage.md`（1 行）。照 `handoff/RC-v0.5.0-pm.md` 第 12 節，沒有重跑。
- **rc.3 的 `cargo test`：** `docs/releases/v0.5.0-rc.3.log`，lib `813 passed; 0 failed; 4 ignored`，`omniplay` 執行檔 24 passed。
