# qa 報告：G7-AV

- **Issue／PR：** issue #31，PR #34（合併 commit `9c5e9df`）

## v0.2.0-rc.2 重測

- **版本：** v0.2.0-rc.3（`0eea37a`）。沿用 v0.2.0-rc.2 的結果，rc.3 的差異只有 nfplay。下表的結果是 v0.2.0-rc.2（`e66788a`）的執行檔測得（pm 決定，`handoff/KICKOFF-pm.md`）
- **執行檔：** `~/.local/bin/nfview-rc`（`/home/foxdie/.local/opt/nfplay/v0.2.0-rc.2/nfview`）
- **日期：** 2026-12-14 17:46～18:00
- **執行環境：** 主 tree 的 `tools/headless.sh`，聲音送 `nfnull`。Netflix 項目在 `RC-v0.2.0` 租約內，經 `tools/nflease.py run --`，片名 81205851。
- **結論：** 同步、丟棄與 `edit list` PASS。REQ-PLAY-101 的效能只記錄，PSS 超過 300 MiB。

| 項目 | 結果 | 證據 |
|---|---|---|
| Netflix 同步與丟棄 | PASS | 第 8 次（17:58:41）：84.38 s，`shown=2011 dropped=0 (0.00%)`，`p95\|err\|=0.8ms`，`max\|err\|=15.0ms`，`nonmono=0`，`license released` |
| Netflix `edit list` | 記錄 | `edit list audio none`，`edit list video media_time=0.083417 empty=0.000000` |
| Netflix 佇列 | 記錄 | `frames=8/8 video_frag=2/2 audio_frag=2/2 pcm=0.992s/1s` |
| REQ-PLAY-101 效能 | 只記錄 | 60 s：`cpu_avg=31.2% cpu_max=46.3% pss_avg=351MiB pss_max=365MiB`，`partial=0`。門檻是 CPU ≤ 40%、PSS ≤ 300 MiB |
| 測試內容 `test-play 30` | PASS | rc=0，`dropped=0 (0.00%)`，`p95\|err\|=0.6ms`，`nonmono=0` |
| 測試內容 `test-seek` | PASS | G6-SEEK 腳本：`first_pts` 和目標相差 ≤ 0.042 s，`sync_p95_2s` 最大 41.9 ms（< 50） |

- 效能量測在租約內，沒有經 `tools/lowload.sh`，依決定 53 只記錄。量測開始時 load 2.72。
- PSS 351 MiB 超過門檻。測試內容（Sintel）的低負載量測也有 320～336 MiB（`docs/qa/G6-SEEK.md`「低負載再測」與 B3-PLAY 的對照組）。是否判 FAIL 由 pm 決定。
- 單元測試（條件 1、3、4）是原始碼項目。主 tree `1d35ffc` 的 `cargo test` 是 `260 passed; 0 failed; 1 ignored`。
