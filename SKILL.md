---
name: taiwan-groundwater
description: "地下水觀測井目錄、年度/歷年水位統計與距平、IoW即時水位、GIS圖台即時著色、地下水管制區GWCONARE、申請與核發資訊與22縣市受理機關、GNSS地層下陷趨勢與圖台、等值線圖檔目錄、下陷開放資料集目錄、CSV匯入趨勢檢定（Mann-Kendall）。資料即時抓取水利署開放資料並快取。Observation-well catalog, annual/historical statistics, IoW realtime levels, GIS map colouring, GWCONARE control areas, application guide and 22-county authorities, GNSS subsidence trends/map, contour and dataset catalogs, CSV trend tests; upstream open data fetched live with cache. 使用者要查地下水觀測井、水位統計/距平、即時地下水位、管制區、鑿井/水權申請、受理機關、GNSS下陷趨勢，或給CSV做趨勢檢定時。Use for groundwater wells, levels, control areas, well/water-rights applications, receiving authorities, subsidence trends and CSV trend tests."
---

# 台灣地下水與地層下陷分析（taiwan-groundwater）

**Taiwan Groundwater & Land-Subsidence Analysis** · Creator: HHHuang · License: MIT · Repo: https://github.com/thorughbred78ai-svg/taiwan-groundwater

## 用途與觸發時機 / Purpose & when to use

地下水觀測井目錄、年度/歷年水位統計與距平、IoW即時水位、GNSS地層下陷趨勢、等值線圖檔目錄、CSV匯入趨勢檢定（Mann-Kendall）。資料即時抓取水利署開放資料並快取。Observation-well catalog, annual/historical level statistics, IoW realtime levels, GNSS subsidence trends, contour catalog and CSV trend tests; upstream open data fetched live with cache.

觸發：使用者要查地下水觀測井、水位統計/距平、即時地下水位、GNSS下陷趨勢，或給CSV做趨勢檢定時。Use for groundwater wells, level statistics, realtime levels, subsidence trends and CSV trend tests.

## 安裝與啟動 / Install & run

```bash
git clone https://github.com/thorughbred78ai-svg/taiwan-groundwater.git
cd taiwan-groundwater
cargo run --release   # http://127.0.0.1:8908（binary名稱 taiwan-groundwater）
# 或下載 GitHub Releases 的 Linux x86_64 binary 直接執行（若該 repo 有 release）
curl http://127.0.0.1:8908/api/health   # 先確認服務已啟動
```

環境變數 / Environment: `PORT`（預設8908）、`IDLE_TIMEOUT_SECS`（預設600，0停用）。
另有 `systemd/` socket activation 單位（127.0.0.1:8908、閒置600秒自動停）可供本機常駐喚醒。

服務僅綁 `127.0.0.1:8908`、無登入、無需 Authorization header。Agent 呼叫前先打健康檢查；連不上時先啟動服務（或確認 socket activation），不要假造結果。The service binds localhost only; health-check before calling and never fabricate results if it is down.

## API 端點 / API endpoints

完整說明見 [docs/API.md](docs/API.md)；MCP 包裝方式見 [mcp/README.md](mcp/README.md)（本 repo 未內建 MCP server，以 HTTP 呼叫為準）。

| 方法 Method | 路徑 Path | 說明 Description | 輸入 Input | 輸出 Output |
|---|---|---|---|---|
| GET | `/` | 網頁介面 Web UI | - | HTML |
| GET | `/api/health` | 健康檢查 | - | JSON {status,service,version} |
| GET | `/api/sources` | 來源與串接狀態 | - | JSON {service,version,verified,sources[{id,name_zh,name_en,data_gov_tw,auth,api,status,records,stale}]} |
| GET | `/api/wells` | 觀測井清單 | query county?,zone?,status?=active|disused|all,q?,limit? | JSON 井清單與來源/年度資訊（含stale標示） |
| GET | `/api/wells/summary` | 距平中位數彙總 | query group?=county|zone | JSON {group,annual_year,rows[{name,wells,active,with_annual,median_annual_avg_m}],note_zh,note_en,stale} |
| GET | `/api/realtime` | IoW即時地下水位 | query county?,q?,limit? | JSON 站清單與{total_stations,fresh_1h,latest_timestamp} |
| GET | `/api/subsidence` | GNSS趨勢（含座標/圖台分類）+等值線目錄 | - | JSON {gnss{...stations,mapped_stations},contours目錄,source_zh,source_en} |
| GET | `/api/subsidence/datasets` | 水利署下陷開放資料集目錄（11筆） | - | JSON {total,integrated,datasets[{name_zh,name_en,url,integrated}]} |
| GET | `/api/map/wells` | GIS圖台即時井點著色 | - | JSON {total,matched,category_counts,points[{lat,lon,level_m,anomaly_realtime_m,category}]}（category=decline/slight-decline/near-normal/rise/unknown；unknown不代表安全） |
| GET | `/api/control-areas` | GWCONARE管制區GeoJSON | - | JSON {level1_features,level2_features,wms_url,official_links,geojson}（幾何簡化約55m，範圍以公告地籍為準） |
| GET | `/api/apply` | 申請與核發資訊+22縣市目錄 | - | JSON {process,documents,fees,timeline,laws,official_links,counties[22]}（非官方整理） |
| GET | `/api/export.csv` | CSV匯出 | query dataset?=wells|county-summary|realtime|gnss|contours|counties|control-areas|subsidence-datasets | CSV |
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

## 輸入輸出 / Input & output notes

上游為水利署開放資料（opendata.wra.gov.tw）與IoW（iot.wra.gov.tw），免金鑰、即時抓取並快取；回應含stale標示時須告知使用者資料可能非最新，上游失敗且無快取時回502類JSON {error}。import的CSV欄位year,well,level_m；含個資欄位會被丟棄並列於dropped_personal_columns。

## 限制 / Limitations

- 年度統計僅最新一年、歷年統計為每井彙總，無逐年水位序列；距平為兩者差值，非長期趨勢檢定。
- 井況個別列縣市/地址不一致、歷年統計個別極值含哨兵值（-99.99等已排除）；分層代碼表未公開於詮釋資料。
- IoW即時站與井況井號無公開對接鍵；圖台僅站名+縣市唯一對接，unknown（灰）不代表安全，Agent不得宣稱安全。
- 管制區幾何簡化約55m，個案是否位於管制區以公告地籍地段與受理機關認定為準；申請資訊非官方整理，電話申請前須確認。
- GNSS趨勢為工具估計非官方速率；跳階站（>15cm月跳階）斜率僅供參考。
- 等值線為圖檔目錄，速率/下陷量數值在KML/SHP內，本工具未解析圖檔內容。
- 資料著作權歸原提供機關所有；僅供統計查詢參考，行政決策請以主管機關最新公告為準並經專業判斷。

## 安全 / Safety

僅綁127.0.0.1、免金鑰；會對水利署開放資料/IoW發出唯讀HTTPS請求（經curl子程序、快取）。Agent引用數據須附來源與stale狀態，不得把距平宣稱為長期趨勢。

- 不要把任何金鑰/token 寫入本檔、README、程式碼或 commit；需要金鑰時用環境變數或單次請求帶入，範例一律佔位符。Never commit keys/tokens; use environment variables or per-request fields with placeholders in docs.
- 本工具為輔助參考，AI 產出須經使用者專業判斷，不得作為行政處分/正式判定之唯一依據。AI output requires professional human judgment and must not be the sole basis for official decisions.

## 雙語摘要 / Bilingual summary

- 繁體中文：台灣地下水與地層下陷分析，本機 Rust axum 服務（`http://127.0.0.1:8908`），端點與限制如上表；先健康檢查、再呼叫、結果附限制說明。
- English: Taiwan Groundwater & Land-Subsidence Analysis, a local Rust axum service at `http://127.0.0.1:8908`. Health-check first, call the endpoints above, and report results together with the stated limitations.
