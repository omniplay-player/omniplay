# DEF-HEADLESS-STOP 合併後的檢查（qa）

- issue：#1189。PR #1190，合併 commit `f2df058e`。
- 檢查的版本：主 tree `eca0eb28`（含 `f2df058e`）的 `tools/headless.sh`。
- 日期：2026-12-29。
- API 額度不足，qa-p 沒有起，由 qa 做。不用帳號與租約。
- 自己的顯示名稱：`nftest-qa1189`。沒有停別人的顯示。
- 順序：照 issue 的注意事項，先做帶名稱的停止，再做不帶名稱的停止。

## 結論：PASS

| 項目 | 結果 |
|---|---|
| 1. 不設 `NF_HEADLESS` 執行 `--stop` | 通過：結束碼 1，有說明訊息，`nftest` 還在 |
| 1. 只帶 `NF_HEADLESS_X11=1` 或 `NF_HEADLESS_IME=fcitx5` | 通過：結束碼 1，不停任何顯示 |
| 2. 用自己的名稱開 1 個顯示，再用同名 `--stop` | 通過：結束碼 0，這個顯示停了 |
| 3. 第 1、2 項做完後使用 `nftest` | 通過：結束碼 0 |
| 文件：`docs/workflow` 的 `--stop` 都帶名稱 | 通過 |

## 1. 開始前

- `pgrep -f "kwin_wayland --virtual --socket <名稱> "` 的程序數：
  - `nftest`：2 個。
  - `nftest-x11`：2 個。
  - `nftest-qa1189`：0 個。

## 2. 帶名稱的停止

1. `NF_HEADLESS=nftest-qa1189 tools/headless.sh true`：結束碼 0。`nftest-qa1189` 有 2 個程序。
2. `NF_HEADLESS=nftest-qa1189 tools/headless.sh --stop`：結束碼 0。
3. 2 s 後：
   - `nftest-qa1189` 有 0 個程序。
   - `nftest` 與 `nftest-x11` 的程序 id 和開始前相同。

## 3. 不帶名稱的停止

3 個指令都用 `env -u NF_HEADLESS` 執行。

| 指令 | 結束碼 | stderr |
|---|---|---|
| `tools/headless.sh --stop` | 1 | `HEADLESS FAIL --stop needs NF_HEADLESS=<socket>; not stopping the shared nftest` |
| `NF_HEADLESS_X11=1 tools/headless.sh --stop` | 1 | `HEADLESS FAIL --stop needs NF_HEADLESS=<socket>; not stopping the shared nftest-x11` |
| `NF_HEADLESS_IME=fcitx5 tools/headless.sh --stop` | 1 | `HEADLESS FAIL --stop needs NF_HEADLESS=<socket>; not stopping the shared nftest-ime` |

- 2 s 後，`nftest` 與 `nftest-x11` 的程序 id 和開始前相同。

## 4. 之後使用 nftest

- 指令：`tools/headless.sh sh -c 'echo WAYLAND_DISPLAY=$WAYLAND_DISPLAY'`，不設 `NF_HEADLESS`。
- 輸出：`WAYLAND_DISPLAY=nftest`，結束碼 0。
- 結束後，`nftest` 與 `nftest-x11` 的程序 id 和開始前相同。

## 5. 文件

- 指令：`rg -n 'headless.sh --stop' docs/workflow`。
- 結果：5 行，都在 `hooks.md` 與 `measure.md`。每行都帶 `NF_HEADLESS=<名稱>`，或寫明沒有名稱時回傳 1。
