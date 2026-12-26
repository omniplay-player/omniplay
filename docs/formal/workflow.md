# 工作流的形式化規格（FORMAL-WORKFLOW）

- 規格：`docs/formal/workflow.tla`。
- 模型設定：`docs/formal/workflow.cfg`。它用修正後的協定。
- 需求：`docs/requirements/formal.md` 的 REQ-FML-001～006、REQ-FML-010～017、REQ-FML-021。
- 決定：lead 決定 225（這份規格）、186 與 192（合併）、203（PASS 就合併）、205（看門狗）、217（home 的建置上限）。

## 1. 結論

| 協定 | `Protocol` | 結果 |
|---|---|---|
| 現在的 `tools/lowload.sh`（先拿鎖，再等負載） | `"lock-first"` | 違反 REQ-FML-011。TLC 找到 2026-12-25 的反例（第 6 節） |
| 修正後（先等負載，再用 `flock -n` 試拿，拿到後再看 1 次負載） | `"load-first"` | 全部性質通過 |

現在的協定不會永遠卡住。`--wait` 逾時（預設 3600 秒）後，`lowload.sh` 會放開鎖。TLC 也確認：現在的協定仍符合 REQ-FML-012，PR 最後會合併。
問題是等待的長度。regress 不需要低負載，但最多要等別人的 1 個 `--wait`。

所以 REQ-FML-011 寫成有上限的 invariant：拿著鎖時，不符合的負載取樣最多 `HeldMax` 次。
這個上限比 `--wait` 小（`HeldMax < WaitMax`）。只檢查「不是永遠」時，TLC 找不到這個問題。

## 2. 執行

本機用 `tla2tools.jar` v1.7.4。sha256 是 `936a262061c914694dfd669a543be24573c45d5aa0ff20a8b96b23d01e050e88`。jar 檔不提交。

修正後的協定（在 repo 的根目錄執行）：

```bash
java -cp tla2tools.jar tlc2.TLC -workers 2 -metadir "$(mktemp -d)" -config docs/formal/workflow.cfg docs/formal/workflow.tla
```

現在的協定（從同一個模型設定產生，只換 `Protocol`）：

```bash
d=$(mktemp -d)
sed 's/"load-first"$/"lock-first"/' docs/formal/workflow.cfg > "$d/current.cfg"
java -cp tla2tools.jar tlc2.TLC -workers 2 -metadir "$d" -config "$d/current.cfg" docs/formal/workflow.tla
```

TLC 停在第 1 個違反，也就是 `HeldWaitBounded`。要看 regress 也在排隊的反例時，再刪掉 `current.cfg` 的 `HeldWaitBounded` 那一行。

## 3. 性質與 REQ 的對照

| REQ | 模型設定的項目 | 種類 |
|---|---|---|
| REQ-FML-010 | `CHECK_DEADLOCK`、`NoDeadlock` | deadlock、invariant |
| REQ-FML-011 | `HeldWaitBounded`、`RegressNotBlocked` | invariant |
| REQ-FML-012 | `PassMerges` | temporal |
| REQ-FML-013 | `MergeOnce` | invariant |
| REQ-FML-014 | `OneLease` | invariant |
| REQ-FML-015 | `SlotLimits` | invariant |
| REQ-FML-016 | `LockHolderAlive`、`PromptOnce`、`PromptOnlyIdle`、`RebootRecovers` | invariant、temporal |
| REQ-FML-017 | `HeldWaitBounded`、`RegressNotBlocked`，用 `Protocol` 切換 | invariant |

- `TypeOK` 檢查變數的型別，沒有對應的 REQ。
- 正常結束的狀態是 `Finished`：PR 都合併，platform-merge 閒置，沒有量測，沒有租約。
- 租約可以隨時重新申請，所以 TLC 內建的 deadlock 檢查很弱。`NoDeadlock` 比較強：還沒到 `Finished` 時，一定有 1 個必做的步驟（`Duty`）可以執行。

## 4. 抽象掉什麼

| 項目 | 模型的寫法 |
|---|---|
| 時間 | 只有步驟，沒有秒數。`--wait` 是 3 次取樣（`WaitMax`）。`--hold` 的連續低負載是 1 次低的取樣 |
| 負載 | 每次取樣只有「高」或「低」，2 種都可能。regress 用 `--max 99`，所以每次都算低 |
| 網路、GitHub、CI | CI 最後會通過。CI 失敗、review FAIL、衝突時，PR 會回到作者。PASS 就失效，不在模型內 |
| 合併 main 後的重審 | 乾淨的合併不重審（決定 192），所以 PASS 保留 |
| 名額 | 1 個 PR 對應 1 個任務。PR 3 個，類型有全部 10 種組合（cargo、py、home）。開 PR 後釋放名額 |
| 上限的值 | 本機 cargo 2、py 2，home 4。PR 只有 3 個，所以 home 的上限 4 碰不到 |
| `merge:hold` | 整個模型最多加 1 次 |
| 量測 | 只有 qa 的 1 個量測，而且是租約下的 Netflix 播放。不用 Netflix 的量測走同一個鎖，沒有另外寫 |
| regress 的 `--wait` 逾時 | platform-merge 會重跑，等於繼續等，所以沒有另外寫 |
| 租約 | 只有原路的 1 個名額。試用的第 2 路、到期、`revoke`、沒有釋放的 license 不在模型內 |
| 其他角色 | coordinator、win-lead、platform 的派工與審查最後會發生。重開機後怎麼叫醒這 3 個角色，不在模型內 |
| 看門狗 | 只有 `merge` 與 `resume-<issue>` 這 2 列。重開機的專用提示（`boot_plan`）不寫：沒有它也能恢復 |

重開機（`Reboot`）最多 1 次，任何時候都可能發生：

- 本機的程序都結束。核心同時放開它們的 flock，所以 `lock` 變成 `None`。鎖檔還在，但不擋住新的程序。
- platform-merge 與本機工作中的 swe 變成閒置，忘記做到哪裡。
- 磁碟上的狀態不變：主 tree 的合併 commit、租約的票、看門狗的 `state.json`。
- GitHub 與 home 不變。

## 5. 對照表：action 與程式

「規則」表示目前沒有程式，由角色照文件做。

| action | 對應 |
|---|---|
| `Dispatch` | 規則：`docs/process/autoflow.md` 第 3 節。coordinator 或 win-lead 執行 `tools/agent_tab.py` |
| `HomeBuildStart` | 規則：`tasks/queue-home.md` 的「建置上限」第 1、6 點（決定 217） |
| `OpenPR` | `tools/issue.py` 的 `c_pr`。home 在這一步放開建置鎖 |
| `ReviewPass` | `tools/issue.py` 的 `c_review`。給 platform-merge 的 prompt 可能遺失 |
| `AddHold`、`RemoveHold` | 規則：lead 加上或拿掉 `merge:hold` 標籤（`docs/workflow/issues.md`） |
| `CIFinish` | `.github/workflows/build.yml` 的 `linux` job。`tools/issue.py` 的 `linux_ci` 讀結果 |
| `UpdateBranch` | 規則：`docs/process/autoflow.md` 第 4.4 節第 4 點 |
| `PickPR` | `tools/pr_queue.py` 的 `c_ready_to_merge`。需要 regress 的條件在 `docs/process/autoflow.md` 第 4.4 節 |
| `MergeLocal` | `tools/issue.py` 的 `c_merge`：查 `merge:hold`，再執行 `git merge --no-ff` |
| `PushMain` | `tools/issue.py` 的 `c_merge`：`git push origin main` |
| `GoIdle` | platform-merge 沒有可以合併的 PR，結束這一輪 |
| `StartMeasure` | qa 執行 `tools/lowload.sh --max 4 -- <指令>` |
| `StartRegress` | platform-merge 執行 `tools/lowload.sh --max 99 --hold 1 -- tools/regress.sh` |
| `FlockWait` | `tools/lowload.sh` 第 1 步：`flock -w "$wait_s"` |
| `HeldSampleHigh`、`HeldSampleLow` | `tools/lowload.sh` 第 2 步的 `below "$(load)"` |
| `HeldGiveUp` | `tools/lowload.sh` 第 2 步的 `give_up`，結束碼 124 |
| `TryLock`、`Recheck` | 修正後的 `tools/lowload.sh`（TD-LOWLOAD-LOAD-FIRST，REQ-FML-020），現在還沒有 |
| `WaitGiveUp` | `tools/lowload.sh` 的 `give_up`，這時沒有拿著鎖 |
| `JobEnd` | `tools/lowload.sh` 第 3 步結束，程序結束時放開鎖 |
| `Grant` | `tools/nflease.py` 的 `grant_local`（qa）與 `grant_home`（win-lead） |
| `HomePlayStart`、`HomePlayEnd` | `tools/nflease.py` 的 `h_run` 開始與結束 |
| `ReturnLease` | `tools/nflease.py` 的 `c_return`（qa）、`h_return` 與 `c_collect`（win-lead） |
| `WatchdogMerge` | `tools/patrol.py` 的 `plan`，`merge` 這一列 |
| `WatchdogResume` | `tools/patrol.py` 的 `plan`，`resume-<issue>` 這一列 |
| `WindowEnd` | `tools/patrol.py` 的 `COOLDOWN`（15 分鐘）過了 |
| `Reboot` | 本機重開機 |

`GetLock`、`JobStep`、`WorkerStep`、`AuthorStep`、`LeaseStep`、`Progress`、`Duty`、`Optional` 是上面 action 的分組，不是另外的步驟。

## 6. 反例（REQ-FML-017）

`Protocol = "lock-first"`，`HeldWaitBounded` 已刪掉。TLC 回報 `RegressNotBlocked` 違反，共 11 個狀態：

| 狀態 | action | 結果 |
|---|---|---|
| 1 | 初始 | PR 1～3 在佇列，鎖沒有人拿 |
| 2 | `Dispatch` | PR 1 開工 |
| 3 | `OpenPR` | PR 1 待審 |
| 4 | `ReviewPass` | PR 1 PASS，platform-merge 開始處理 |
| 5 | `PickPR` | PR 1 要跑 regress |
| 6 | `StartRegress` | regress 執行 `flock -w`，`job[regress] = "queue"` |
| 7 | `Grant` | qa 拿到租約 |
| 8 | `StartMeasure` | qa 的量測執行 `flock -w`，`job[qa] = "queue"` |
| 9 | `FlockWait` | qa 拿到鎖，`lock = "qa"`，`job[qa] = "heldwait"` |
| 10 | `HeldSampleHigh` | 負載高，`held = 1`。qa 不放開鎖 |
| 11 | `HeldSampleHigh` | 負載還是高，`held = 2`。regress 還在排隊 |

這和 2026-12-25 相同：qa 拿著 nfperf.lock 等負載低於 4，platform-merge 的 regress 一直排隊。

不刪 `HeldWaitBounded` 時，反例更短，共 6 個狀態：初始、`Grant`、`StartMeasure`、`FlockWait`、`HeldSampleHigh`、`HeldSampleHigh`。這時 regress 還沒開始。

轉成回歸測試（REQ-FML-005）是 TD-LOWLOAD-LOAD-FIRST 的工作：

1. 先啟動高負載下等待的量測。
2. 再啟動 regress。
3. 檢查 regress 的等待不超過 `--hold` 加 5 秒。

## 7. 公平性假設

| 假設 | 意思 |
|---|---|
| `WF_vars(Progress)` | 任務從派工到合併的步驟一直可以做時，最後會做。包含：派工、作者、CI、review、platform-merge、看門狗、regress |
| 同上，`RemoveHold` 在 `Progress` 內 | `merge:hold` 最後會拿掉 |
| `WF_vars(JobStep(Qa))` | qa 的量測不會停在中間。拿到鎖的指令最後會結束 |
| `SF_vars(GetLock(Regress))` | 鎖一再空出來時，regress 最後會搶到 1 次 |

- 一次執行中，`Progress` 的步驟數有限，所以用 1 個假設就夠，不用每個 action 各寫 1 個。
- `AddHold`、`Grant`、`StartMeasure`、`HomePlayStart`、`Reboot` 沒有公平性假設。它們可能發生，也可能不發生。
- 負載可以一直是高的。

`SF_vars(GetLock(Regress))` 是必要的。拿掉後，TLC 找到 regress 永遠搶不到鎖的反例。
修正後的協定沒有排隊順序，每次都用 `flock -n` 重試。所以 `tools/lowload.sh` 的重試間隔要短，regress 才搶得到 2 次量測之間的空檔。

## 8. 取捨：regress 優先（REQ-FML-021）

修正後，等低負載的量測不拿鎖。regress 可能一直先拿到鎖，量測就一直拿不到，最後逾時（結束碼 124）。
這可以接受，regress 優先。模型沒有要求量測最後會執行。

## 9. 已知的差異

- `tools/nflease.py` 的 `c_return` 不檢查播放是否還在執行。模型假設角色照規則做：播放結束後才歸還（`docs/process/autoflow.md` 第 6.1 節）。如果先歸還，`OneLease` 的「播放的人都有租約」就不成立。
- home 的建置鎖還沒有程式。模型假設同一時間只有 1 個持有者。
