# TD-YT-LOAD-TIME 驗收 2：YouTube 首頁與搜尋的載入時間（qa，issue #859）

- 日期：2026-12-25 23:10（台北）。
- 執行檔：main 84426f65 的 release build（含 #862）。從 commit 用 `git archive` 建置。
- 方式：
  - 主 tree 的 `tools/headless.sh` 開 `browse`，用真實的 YouTube cookie。YouTube 不用租約。
  - 每次都新啟動 browse。3 s 時點 YouTube 分頁。
  - 首頁 3 次，搜尋 1 次。搜尋在第 4 次啟動，16 s 時輸入「Sintel」，18 s 送出。
- t 是 browse 啟動後的秒數。差是和上一步相差的秒數。

## 首頁

| 步驟 | 第 1 次 t | 差 | 第 2 次 t | 差 | 第 3 次 t | 差 |
|---|---|---|---|---|---|---|
| 點 YouTube 分頁 | 3.017 | — | 3.002 | — | 3.001 | — |
| ytbg-start | 3.042 | 0.025 | 3.036 | 0.034 | 3.043 | 0.042 |
| client-info | 6.615 | 3.573 | 6.167 | 3.131 | 6.430 | 3.387 |
| po-token | 6.615 | 0.000 | 6.167 | 0.000 | 6.430 | 0.000 |
| request | 6.615 | 0.000 | 6.167 | 0.000 | 6.430 | 0.000 |
| response | 8.705 | 2.090 | 6.755 | 0.588 | 6.961 | 0.531 |
| parsed | 8.767 | 0.062 | 6.808 | 0.053 | 6.985 | 0.024 |
| first-card | 8.768 | 0.001 | 6.808 | 0.000 | 6.985 | 0.000 |
| 點分頁到 first-card | 5.751 | | 3.806 | | 3.984 | |

- 第 4 次啟動（搜尋那一次）的首頁：ytbg-start 3.079、client-info 7.036（差 3.957）、response 8.566（差 1.530）、parsed 8.594、first-card 8.594。
- 4 次都有 `ytbg-start`。
- 花最多時間的是 ytbg-start 到 client-info：3.131～3.957 s。這段是輔助程序載入網頁、讀 `ytcfg`。4 次的輔助程序 log 都有 1 次 `load cancelled; waiting up to 10 s for the next load`，之後 `next load finished after cancel`。
- po-token 與 request 和 client-info 同一個時間。browse 的首頁不等 PO token。
- 第 2 大的是 request 到 response：0.531～2.090 s。

## 搜尋

| 步驟 | t | 差 |
|---|---|---|
| request | 18.000 | — |
| response | 18.774 | 0.774 |
| parsed | 18.783 | 0.009 |
| first-card | 18.784 | 0.001 |

- 搜尋時輔助程序已經啟動，所以沒有 ytbg-start、client-info、po-token 這 3 步。

## log 原文

每次的 `youtube load page=… step=… t=…` 行，照 log 的順序：

```
第 1 次（首頁）
youtube load page=home step=ytbg-start t=3.042
youtube load page=home step=skeleton
youtube load page=home step=client-info t=6.615
youtube load page=home step=po-token t=6.615
youtube load page=home step=request t=6.615
youtube load page=home step=response t=8.705
youtube load page=home step=parsed t=8.767
youtube load page=home step=first-card t=8.768

第 2 次（首頁）
youtube load page=home step=ytbg-start t=3.036
youtube load page=home step=skeleton
youtube load page=home step=client-info t=6.167
youtube load page=home step=po-token t=6.167
youtube load page=home step=request t=6.167
youtube load page=home step=response t=6.755
youtube load page=home step=parsed t=6.808
youtube load page=home step=first-card t=6.808

第 3 次（首頁）
youtube load page=home step=ytbg-start t=3.043
youtube load page=home step=skeleton
youtube load page=home step=client-info t=6.430
youtube load page=home step=po-token t=6.430
youtube load page=home step=request t=6.430
youtube load page=home step=response t=6.961
youtube load page=home step=parsed t=6.985
youtube load page=home step=first-card t=6.985

第 4 次（首頁與搜尋）
youtube load page=home step=ytbg-start t=3.079
youtube load page=home step=skeleton
youtube load page=home step=client-info t=7.036
youtube load page=home step=po-token t=7.036
youtube load page=home step=request t=7.036
youtube load page=home step=response t=8.566
youtube load page=home step=parsed t=8.594
youtube load page=home step=first-card t=8.594
youtube load page=search step=request t=18.000
youtube load page=search step=skeleton
youtube load page=search step=response t=18.774
youtube load page=search step=parsed t=18.783
youtube load page=search step=first-card t=18.784
```

- `step=skeleton` 這行的時間寫在行首的 `[browse] t=`，行尾沒有 `t=`，所以不列在表裡。
- skeleton 的時間：首頁 3.058、3.052、3.059、3.095，搜尋 18.014。
- 4 次的結束碼都是 0。
