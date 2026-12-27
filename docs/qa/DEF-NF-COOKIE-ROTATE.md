# DEF-NF-COOKIE-ROTATE 驗收（issue #1066，PR #1079）

- 版本：main `399e1f3c`，release 建置。
- 租約：qa 自己領 Netflix 租約（DEF-NF-COOKIE-ROTATE，到 05:13）。播完已歸還（`returned DEF-NF-COOKIE-ROTATE`）。
- 片子：81205851。每次播約 20 秒，用 `20:key=q` 停止。
- 執行方式：`tools/nflease.py run -- tools/headless.sh omniplay play 81205851`。
- log 在寫檔前已過濾 cookie 的值、URL 參數與長字串。

## 結果

| 項 | 結果 | 判定 |
|---|---|---|
| 1. 第 1 次播放有 `cookie rotated … saved=1` | 有 | PASS |
| 2. 第 2 次播放沒有 205000 | 沒有 | PASS |
| 3. log 沒有 cookie 的值，license 已釋放 | 是 | PASS |

## 2 次播放

| 次 | 開始 | 結束 | 結束碼 | 畫面 | license |
|---|---|---|---|---|---|
| 1 | 04:53:45 | 04:54:12 | 0 | `shown=441 dropped=0`，`decode_errors=0` | `license released` |
| 2 | 04:59:22 | 04:59:48 | 0 | `shown=448 dropped=0`，`decode_errors=0` | `license released` |

第 2 次在第 1 次結束後 310 秒開始。

## log

2 次都有下面 3 行，順序相同：

```
[netflix] set-cookie req=site names=gsid,profilesNewSession
[netflix] set-cookie req=msl names=NetflixId,SecureNetflixId
[netflix] cookie rotated names=NetflixId,SecureNetflixId saved=1
```

- 2 次的 log 都沒有 `205000`。第 2 次的 manifest 是 `manifest ok: movieId 81205851`。
- 2 次的 log 都沒有 `cookie:` 標頭。過濾規則沒有遮到任何 cookie 的值。cookie 只出現名稱。
- 播完後 `nflease.py status` 是 `holder: none`，沒有記錄未釋放的 license。
- 每次播放都送新的 cookie（`saved=1` 出現 2 次）。這次的 2 次播放都沒有碰到 205000，所以沒有測到「轉換後的 cookie 解決 205000」的情況。這次確認的是：轉換的 cookie 存檔後，下一次播放照常。
