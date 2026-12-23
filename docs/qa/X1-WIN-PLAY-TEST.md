# qa 報告：X1-WIN-PLAY-TEST

- **Issue：** #521（PR #523）
- **合併 commit：** `44137dc3`（0.17.0）。測試報告 `docs/test-reports/X1-WIN-PLAY-TEST.md`。
- **版本：** v0.17.0-rc.1（`381227e2`）
- **日期：** 2026-12-24
- **判定：** PASS（Linux）。Windows 的 PlayReady 播放由 home（win-lead）確認，本報告不含。

## 方式

- 執行檔：`~/.local/bin/omniplay-rc`（`omniplay 0.1.0 (381227e2)`）。
- 指令：主 tree 的 `tools/headless.sh` 加 `omniplay-rc browse --fake tests/fixtures/browse`（`ca73e98f` 的 fixture）。每次執行都設暫時的 `HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`、`XDG_STATE_HOME`。
- 播放的 log 取自 UX-HOME-REFRESH 驗收的同一批執行（`docs/qa/UX-HOME-REFRESH.md`）。

## 結果

| 驗收項目 | 結果 | 判定 |
|---|---|---|
| Linux 播測試內容，流程不變 | 從主打區播 81005：`play service=netflix id=81005`，`[video] path=cdm scheme=cenc`，`playing`，`frames: shown=207 dropped=0`，`cdm: nonmono=0 decode_errors=0`，`play end id=81005 via=Esc license released` | PASS |
| `external` 在 Linux 是 `None` | 14 次執行的 log 都沒有 `external` 字樣。播放都在本程序內，走 CDM 路徑 | PASS |
| 換集與詳細頁的播放 | 從詳細頁播影集 81016 第 1 集，按 `n` 換第 2 集：2 次都是 `play service=netflix`、`path=cdm`，`play end ... via=next` 與 `via=Esc`，都有 `license released`。`dropped=0` | PASS |
| 沒有當機 | 14 次執行的 log 都沒有 `panic` | PASS |
