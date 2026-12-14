# 平台 roadmap（全原生 player）

使用者要求做全原生 player（coordinator 轉達，2026-12-14）。lead 的規畫與研究範本在 `docs/platforms/plan.md`。本檔由 pm 維護排序。

## 1. 排序原則（使用者決定，coordinator 轉達，2026-12-14）

使用者原話：「都做，但要排序，先做市佔率高的。還有 linux 優先」。

1. Linux 第一。Linux 就是目前的主線，先把 Linux player 做完整。
2. 其他 9 個平台依市佔率由高到低排，X0 研究與後續開發都照這個順序。
   - 市佔率用裝置或作業系統的市佔率，附來源與日期。
   - 手機、電腦、電視的市佔率母體不同。pm 用各平台的裝置數或活躍裝置數比較，換算方式寫在第 3 節。
3. 研究結論是不可行時，在排序表寫「不可行」與原因，移到最後。例如服務的 license 伺服器拒絕非官方用戶端（lead 決定 55 第 3 點）。
4. 使用者補裝置清單後，pm 只調整實測順序，研究與開發順序不變。
5. pm 先前「Roku 排最後」的決定作廢，Roku 照市佔率排。

## 2. 研究名額（pm 決定，2026-12-14）

- swe 同時最多 3 個的上限不變（AGENTS.md）。
- 研究任務最多同時 2 個：服務研究 `R-*` 1 個，平台研究 `X0-*` 1 個。
- 條件：v0.3.0、v0.4.0 有可以派的開發任務時，開發任務優先。研究只用剩下的名額。

## 3. 排序

數字由 pm 查詢公開資料（2026-12-14）。各平台公布的指標不同，排序時依下列規則比較：

- 數字大的排前面。
- 數字接近時，活躍裝置數排在累計出貨數前面。累計出貨含已淘汰的機器，會偏高。
- iOS 用 iPhone 的使用中裝置數。這個數字不含 iPad，實際的 iOS 裝置更多。

| 順序 | 平台 | 研究任務 | 裝置數 | 指標 | 時間點 | 來源 | 備註 |
|---|---|---|---|---|---|---|---|
| 1 | Linux | —（主線） | 桌面份額 6.12% | StatCounter 桌面網頁瀏覽份額 | 2026-11 | https://gs.statcounter.com/os-market-share/desktop/worldwide | 使用者決定第一，不依市佔率 |
| 2 | Android（手機、平板） | X0-android | 超過 30 億 | 活躍裝置 | 2026-05 | Google I/O 2026，二手報導 https://techeconomy.ng/12-major-andriod-annoucements-at-google-i-o-2026-gemini-ai-transforms-smartphones | Google 沒有寫明是月活躍。X0-android 結論：預期不可行，等 T1 實測（lead 決定 61） |
| 3 | iOS（iPhone、iPad） | X0-ios | 超過 16 億（只算 iPhone） | 使用中的 iPhone（估計） | 2026 年底預估 | Morgan Stanley，引自 AppleInsider https://appleinsider.com/articles/26/11/17/iphone-relatively-safe-while-the-rest-of-the-smartphone-market-contracts | 加上 iPad 後多於 Windows。Apple 全產品活躍裝置超過 25 億（Apple 8-K，2025-12-27）。X0-ios 結論：iPhone 預期不可行，iPad 要實測，等 T1（lead 決定 62） |
| 4 | Windows | X0-windows | 超過 16 億 | 月活躍裝置 | 2026-04-29 | Microsoft FY26 Q3 https://www.microsoft.com/en-us/investor/events/fy-2026/earnings-fy-2026-q3 | X0-windows 結論：路徑 A 預期不可行，路徑 B 要實測，等 T1、T3（lead 決定 63） |
| 5 | Android TV／Google TV | X0-androidtv | 超過 3 億 | 月活躍裝置 | 2026-05-19 | Google Android Developers Blog https://android-developers.googleblog.com/2026/05/increase-google-tv-app-discovery.html | X0-androidtv 結論跟著 Android 的 T1 |
| 6 | Fire TV | X0-firetv | 超過 3 億 | 累計售出裝置 | 2026-01 | Amazon https://www.aboutamazon.com/news/devices/new-fire-tv-upgrades-features-2026 | 累計數，排在同數字的活躍數之後。X0-firetv 結論：預期不可行，等 T1-FTV |
| 7 | macOS | X0-macos | 約 2.6 億 | Mac 安裝基數（估計） | 2026-04 | Horace Dediu，引自 MacDailyNews https://macdailynews.com/2026/04/14/mac-user-base-could-double-over-the-next-decade-horace-dediu/ | 安裝基數是使用中的裝置。和 Tizen 的累計出貨數接近，依第 3 節排在前面（pm 更正，2026-12-14）。X0-macos 結論：路徑 A 預期不可行，路徑 B 要實測（lead 決定 65） |
| 8 | Samsung Tizen | X0-tizen | 約 2.7 億 | 累計出貨的智慧電視 | 2023 年底 | Samsung，引自 invidis https://invidis.com/news/2024/06/tizen-os-270m-devices-run-on-samsung-platform/ | 數字已過時。原排第 7，pm 依第 3 節更正為第 8。X0-tizen 在更正前已派，照常做完。X0-tizen 結論：預期不可行，等 T1-TZ |
| 9 | LG webOS | X0-webos | 約 2.6 億 | 累計搭載 webOS 的裝置 | 2025 年底 | LG，引自 Financial News https://en.fnnews.com/news/202601121532479945 | 累計數，排在同數字的 macOS 之後 |
| 10 | Roku | X0-roku | 超過 1 億 | 串流家戶 | 2026 Q3 | Roku Q3 2026 股東信 https://image.roku.com/bWFya2V0aW5n/3Q26-Shareholder-Letter.pdf | 算的是家戶，不是裝置 |
| 11 | Apple TV（tvOS） | X0-tvos | 約 4,500 萬 | 活躍裝置（估計） | 2025 年初 | Skillademia https://www.skillademia.com/statistics/apple-statistics | 來源可信度低，沒有官方數字 |

- 台灣的智慧電視作業系統市佔找不到，所以只用全球數字。
- 數字會過時。每次派下一個 X0 研究前，pm 重新確認下一名與它後面 1 名的順序。
