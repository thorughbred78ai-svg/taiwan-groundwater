# API 說明 / API Reference — taiwan-groundwater

台灣地下水與地層下陷分析 / Taiwan Groundwater & Land-Subsidence Analysis · Creator: HHHuang · MIT

Base URL: `http://127.0.0.1:8908`（僅綁 127.0.0.1、無登入、無需 Authorization header；個別端點的金鑰需求見下表與限制）

地下水觀測井目錄、年度/歷年水位統計與距平、IoW即時水位、GNSS地層下陷趨勢、等值線圖檔目錄、CSV匯入趨勢檢定（Mann-Kendall）。資料即時抓取水利署開放資料並快取。Observation-well catalog, annual/historical level statistics, IoW realtime levels, GNSS subsidence trends, contour catalog and CSV trend tests; upstream open data fetched live with cache.

## 啟動 / Run

```bash
cargo run --release   # http://127.0.0.1:8908
curl http://127.0.0.1:8908/api/health
```

環境變數 / Environment: `PORT`（預設8908）、`IDLE_TIMEOUT_SECS`（預設600，0停用）。

## 端點 / Endpoints

| 方法 Method | 路徑 Path | 說明 Description | 輸入 Input | 輸出 Output |
|---|---|---|---|---|
| GET | `/` | 網頁介面 Web UI | - | HTML |
| GET | `/api/health` | 健康檢查 | - | JSON {status,service,version} |
| GET | `/api/sources` | 來源與串接狀態 | - | JSON {service,version,verified,sources[{id,name_zh,name_en,data_gov_tw,auth,api,status,records,stale}]} |
| GET | `/api/wells` | 觀測井清單 | query county?,zone?,status?=active|disused|all,q?,limit? | JSON 井清單與來源/年度資訊（含stale標示） |
| GET | `/api/wells/summary` | 距平中位數彙總 | query group?=county|zone | JSON {group,annual_year,rows[{name,wells,active,with_annual,median_annual_avg_m}],note_zh,note_en,stale} |
| GET | `/api/realtime` | IoW即時地下水位 | query county?,q?,limit? | JSON 站清單與{total_stations,fresh_1h,latest_timestamp} |
| GET | `/api/subsidence` | GNSS趨勢+等值線目錄 | - | JSON {gnss{...stations},contours目錄,source_zh,source_en} |
| GET | `/api/export.csv` | CSV匯出 | query dataset?=wells|county-summary|realtime|gnss|contours | CSV |
| POST | `/api/import` | CSV趨勢檢定（不存檔） | {csv:"year,well,level_m\n2015,A,12.4\n..."} | JSON {rows_used,rows_skipped,dropped_personal_columns,groups[趨勢檢定結果],note_zh} |

## curl 範例 / Examples

```bash
curl http://127.0.0.1:8908/api/health
curl http://127.0.0.1:8908/api/sources
curl "http://127.0.0.1:8908/api/wells?county=桃園市&limit=20"
curl "http://127.0.0.1:8908/api/wells/summary?group=county"
curl "http://127.0.0.1:8908/api/realtime?limit=20"
curl -X POST http://127.0.0.1:8908/api/import -H 'content-type: application/json' \
  -d '{"csv":"year,well,level_m\n2015,A,12.4\n2016,A,12.1\n2017,A,11.9"}'
```

## 輸入輸出 / Input & output

上游為水利署開放資料（opendata.wra.gov.tw）與IoW（iot.wra.gov.tw），免金鑰、即時抓取並快取；回應含stale標示時須告知使用者資料可能非最新，上游失敗且無快取時回502類JSON {error}。import的CSV欄位year,well,level_m；含個資欄位會被丟棄並列於dropped_personal_columns。

## 錯誤處理 / Errors

參數不合法時回 4xx 與 JSON 錯誤訊息（部分端點為中英雙語 `{error,error_zh}`）；上游資料抓取失敗時，具快取的端點回舊快取並標示 `stale`，無快取時回 502 類錯誤。Agent 應把錯誤原文與狀態碼回報使用者，不要以猜測值替代。On error, report the status code and message verbatim; do not substitute guessed values.

## 限制與安全 / Limitations & safety

- 年度統計僅最新一年、歷年統計為每井彙總，無逐年水位序列；距平為兩者差值，非長期趨勢檢定。
- 井況個別列縣市/地址不一致、歷年統計個別極值含哨兵值（-99.99等已排除）；分層代碼表未公開於詮釋資料。
- IoW即時站與井況井號無公開對接鍵，不做逐井配對。
- GNSS趨勢為工具估計非官方速率；跳階站（>15cm月跳階）斜率僅供參考。
- 等值線為圖檔目錄，速率/下陷量數值在KML/SHP內，本工具未解析圖檔內容。
- 資料著作權歸原提供機關所有；僅供統計查詢參考，行政決策請以主管機關最新公告為準並經專業判斷。

- 僅綁127.0.0.1、免金鑰；會對水利署開放資料/IoW發出唯讀HTTPS請求（經curl子程序、快取）。Agent引用數據須附來源與stale狀態，不得把距平宣稱為長期趨勢。
- 金鑰/token 不得寫入 repo 或文件；範例一律佔位符。Never write keys/tokens into the repo or docs.
