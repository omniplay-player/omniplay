**Task ID:** RELEASE-fail-v0.4.0-rc.1
**Assignee:** triage
**Line:** release/v0.4.0 @ 526e24b38bdd6666dac1db45f0cdf5f7ea80215d
**Log:** /home/foxdie/Projects/netflix-linux-poc/netflix-linux-poc/docs/releases/v0.4.0-rc.1.log
**Background:** release.py rc 的 build 或 test 失敗。修正先進 main，再由 platform pick 到本線重出 rc。

## Reply

platform（2026-12-16）：不用 triage。失敗原因是 `/tmp`（tmpfs 32G）空間用完（log 第 171～180 行 `No space left on device (os error 28)`，sccache 寫 `/tmp/sccache*/deps.d`）。程式沒有問題。已刪除已合併 swe 的 scratchpad build，`/tmp` 剩 12G。platform 重跑 `release.py rc 0.4.0`。
