# DEF-HEADLESS-STOP：清理自己的無頭 KWin 時停到共用的 nftest

- 回報：pm（來源 coordinator），2026-12-28。
- 事件：swe-578（#1187，PR #1188）清理自己的測試 KWin，2026-12-28 20:43:43 停到共用的 `nftest`。20:44:07 重新啟動。`nftest-x11` 沒有受影響。
- 結論：直接原因是 swe 的指令少帶 `NF_HEADLESS`。工具也有缺陷：`--stop` 沒有指定名稱時，不報錯，直接停共用的預設顯示。文件也只寫了不帶名稱的停止方式。
- 高風險：不屬於決定 259 的 8 項。`tools/headless.sh` 不在第 6 項的流程工具清單，也不在第 4 項的守門清單（`tools/hooks/`）。pm 可以直接開任務，不用標「需 lead」。

## 1. 經過（swe-578 的 session 紀錄）

1. swe 用 2 個自己的顯示做實測：`nftest-swe578`（Wayland）與 `nftest-swe578x`（X11）。每次執行都在同一行用 `env NF_HEADLESS=<名稱> ... tools/headless.sh ...` 指定名稱。`NF_HEADLESS` 只對這 1 個指令有效。
2. 20:43:26 的指令在最後 1 行清理：

   ```
   $H --stop >/dev/null; NF_HEADLESS=nftest-swe578x $H --stop
   ```

   第 1 個 `--stop` 要停 `nftest-swe578`，但沒有帶 `NF_HEADLESS`。第 2 個有帶名稱。
3. `tools/headless.sh` 的 `--stop` 沒有名稱時，用預設的 socket `nftest`（第 25 行），再執行 `pkill -f "kwin_wayland --virtual --socket nftest "`（第 30 行）。共用的 `nftest` 在 20:43:43 停止。
4. 同一個指令最後的 `pgrep` 列出 `nftest-swe578` 仍在執行。swe 在 20:43:48 帶名稱停掉它，發現 `nftest` 也停了。20:44:07 用 `tools/headless.sh true` 重新啟動 `nftest`，並通知 coordinator。

`pkill` 的比對沒有問題。比對字串在 socket 名稱後有 1 個空格，`--socket nftest ` 不會比對到 `--socket nftest-swe578 `。停錯的原因只是名稱用了預設值。

swe 在更早的另 1 個指令用過 `export NF_HEADLESS=nftest-swe578`。Bash 工具每次呼叫都是新的 shell，`export` 不會帶到下一次呼叫。swe 可能以為名稱還在。這點是推論，session 紀錄沒有寫原因。

## 2. 為什麼算工具的缺陷

- `--stop` 沒有指定名稱時，停的是所有 agent 共用的顯示。工具沒有提示，也不檢查有沒有程式還連在上面。指令只要少 1 個環境變數，就會停到共用的顯示。
- 開啟時少帶名稱，只是把測試開在共用的顯示上，影響小。停止時少帶名稱，會中斷別人的測試。2 種錯誤的影響不對稱，工具必須擋下後者。
- 這不是第 1 次。`handoff/G5-FIX.md` 第 55 行記過：有人在 AC5 執行中途停掉共用的 `nftest`，結果是 `Connection reset by peer` 與 exit 1。
- 文件寫的停止方式不帶名稱：
  - `docs/workflow/hooks.md` 第 165 行：「停止：`tools/headless.sh --stop`。」
  - `docs/workflow/measure.md` 第 100 行：「`tools/headless.sh --stop`：停止無頭 compositor。」
  - 「測完用同一個名稱 `--stop`，不要停共用的 `nftest`」只寫在舊的交接單（`handoff/TD-UI-REPAINT.md` 第 35 行、`handoff/TD-AUDIO-STATS.md` 第 46 行）。`AGENTS.md` 與 issue 範本都沒有寫。
- 中斷的影響：KWin 的 log 在重新啟動時會覆寫（`>"$LOG"`），所以 20:43 以前連在 `nftest` 上的程式已經查不到。有沒有測試中斷，只能由 qa、platform-merge 依 pm 的交接單自己確認。

## 3. 修正建議

### 3.1 工具：`tools/headless.sh`

沒有設 `NF_HEADLESS` 時，`--stop` 不停任何顯示，印錯誤並回傳 1：

```
HEADLESS FAIL --stop needs NF_HEADLESS=<socket>; not stopping the shared <socket>
```

- 要停共用的顯示時，明確寫名稱：`NF_HEADLESS=nftest tools/headless.sh --stop`。X11 與輸入法的預設顯示（`nftest-x11`、`nftest-ime`）也一樣。
- 現有呼叫不受影響：`tools/qa_run.py` 第 172 行用 `NF_HEADLESS=nftest-qa` 呼叫 `--stop`（`tools/patrol.py` 第 668 行經過它）。qa-p 的 `tools/hooks/qa_guard.py` 已經擋下 `tools/headless.sh --stop`，不用改。
- 不建議用「顯示上還有程式就不停」的做法。要列出連在 Wayland socket 上的程式，比上面的做法複雜很多。

### 3.2 文件

- `docs/workflow/hooks.md` 第 165、170 行與 `docs/workflow/measure.md` 第 100 行：停止方式改成帶名稱，並寫明 `nftest`、`nftest-x11` 是共用的顯示，一般不要停。
- 同一段加 1 條規則：要開自己的顯示時，用 `NF_HEADLESS=<自己的名稱>`，測完用同一個名稱 `--stop`。Bash 工具的 `export` 不會帶到下一次呼叫，每個指令都要自己帶名稱。

### 3.3 Scope

- `tools/headless.sh`
- `docs/workflow/hooks.md`
- `docs/workflow/measure.md`

只改 shell 與文件，可以算 `py` 任務。

## 4. 驗收條件

1. 不設 `NF_HEADLESS`，執行 `tools/headless.sh --stop`：回傳 1，stderr 有 `HEADLESS FAIL --stop needs NF_HEADLESS`，`pgrep -f "kwin_wayland --virtual --socket nftest "` 的結果不變。
2. `NF_HEADLESS_X11=1 tools/headless.sh --stop` 與 `NF_HEADLESS_IME=fcitx5 tools/headless.sh --stop`：一樣回傳 1，不停任何顯示。
3. `NF_HEADLESS=nftest-tri tools/headless.sh true` 後，執行 `NF_HEADLESS=nftest-tri tools/headless.sh --stop`：回傳 0，`nftest-tri` 停止，`nftest` 與 `nftest-x11` 仍在執行。
4. `tools/qa_run.py` 與 `tools/patrol.py` 的現有測試通過（CI）。
5. 第 3.2 節的 3 處文件不再有不帶名稱的 `--stop`。用 `rg -n 'headless.sh --stop' docs/workflow` 檢查。

驗收第 1、2 項不要在共用的 `nftest` 有測試執行時做。新的程式第 1、2 項不會停任何顯示。但若改錯了，會停到共用的顯示。先用第 3 項確認帶名稱的停止正常，再做第 1、2 項。
