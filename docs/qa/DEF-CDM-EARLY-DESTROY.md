# QA 報告：DEF-CDM-EARLY-DESTROY

- **判定：** PASS
- **版本：** main `a963499`（合併 commit `995d6d0`）。不是 rc。出 rc 後要用 rc 執行檔重測。
- **執行檔：** 主 tree 的 `target/release/nfplay`、`target/release/examples/early_destroy`。條件 2 用 qa 自己的暫時 build（見下方）。
- **日期：** 2026-12-14
- **Netflix 實測：** 不需要。

## 驗收條件結果

| 條件 | 結果 | 證據 |
|---|---|---|
| 1. `early_destroy` 的 `load`、`challenge` 立刻 drop，各 5 次，exit 0，沒有新 core | PASS | `load: 0 0 0 0 0`，`challenge: 0 0 0 0 0` |
| 2. `LICENSE_URL` 改壞，`nfview test-video` 3 次，rc=1，印出 `decoder error` | PASS | 3 次都 rc=1，都印出 `decoder error`，沒有 core |
| 3. `test-play` 正常播放與 `NFPLAY_CDM_DECODE=1` 播放都 exit 0 | PASS | 各 2 次都 exit 0。另外 vo=gpu 播 10 次也都 exit 0（見 `docs/qa/DEF-EXIT-SEGV.md`） |

## 條件 1

```
$ NOWAIT=1 ./target/release/examples/early_destroy load        # 5 次
load: 0 0 0 0 0
$ NOWAIT=1 ./target/release/examples/early_destroy challenge   # 5 次
challenge: 0 0 0 0 0
```

`coredumpctl list` 裡 `early_destroy` 的 core 都來自 triage worktree 的執行檔，時間在 03:51 以前。主 tree 的執行檔沒有 core。

## 條件 2

qa 不改主 tree 的程式碼。測試步驟：

1. 在 scratchpad 建 detached worktree（`git worktree add --detach <路徑> a963499`）。這不會建立分支。
2. 把 `src/testcontent.rs` 的 `LICENSE_URL` 改成 `https://cwip-shaka-proxy.appspot.com/qa_broken_no_such_path`。
3. 執行 `cargo build --release --locked --bin nfview`。
4. 執行 `nfview test-video 10` 3 次。
5. 用 `git worktree remove --force` 刪除這個 worktree。改動沒有 commit。

```
run1 rc=1
decoder error: https://cwip-shaka-proxy.appspot.com/qa_broken_no_such_path: status code 404
run2 rc=1
decoder error: https://cwip-shaka-proxy.appspot.com/qa_broken_no_such_path: status code 404
run3 rc=1
decoder error: https://cwip-shaka-proxy.appspot.com/qa_broken_no_such_path: status code 404
```

這個執行檔在 `coredumpctl list` 沒有任何 core。

## 條件 3

```
plain1 rc=0
cdmdecode1 rc=0
plain2 rc=0
cdmdecode2 rc=0
cores 2 -> 2
```

指令是 `nfplay test-play vo=null ao=null length=2`，有和沒有 `NFPLAY_CDM_DECODE=1` 各跑 2 次。

## v0.2.0-rc.2 重測

- **版本：** v0.2.0-rc.3（`0eea37a`）。沿用 v0.2.0-rc.2 的結果，rc.3 的差異只有 nfplay。下表的結果是 v0.2.0-rc.2（`e66788a`）的執行檔測得（pm 決定，`handoff/KICKOFF-pm.md`）
- **執行檔：** `~/.local/bin/nfview-rc`（`/home/foxdie/.local/opt/nfplay/v0.2.0-rc.2/nfview`）。條件 2 用 `051611e` 改壞 `LICENSE_URL` 後的 build
- **日期：** 2026-12-14 17:05～17:09
- **執行環境：** 主 tree 的 `tools/headless.sh`，聲音送 `nfnull`。
- **結論：** PASS（條件 1～3）。

| 項目 | 結果 | 證據 |
|---|---|---|
| 1 `early_destroy` 各 5 次 | PASS | `early load: 0 0 0 0 0`，`early challenge: 0 0 0 0 0` |
| 2 改壞 `LICENSE_URL`，3 次 | PASS | 3 次都 rc=1，`decoder error: ... status code 404`，core 0 個 |
| 3 正常與 `NFPLAY_CDM_DECODE=1` | PASS | 各 2 次，都 rc=0 |

- 條件 2 要改原始碼再 build，所以不能用 rc 執行檔。改動只有 `src/testcontent.rs` 的 1 行網址。

原始資料：`/tmp/claude-1000/-home-foxdie-Projects-netflix-linux-poc-netflix-linux-poc/3ddc8284-e2f1-4c86-bc7c-2ad6a7a5b40f/scratchpad/rc022/`（本機，沒有 commit）。
