# Taiwan Groundwater — Wells, subsidence and trends

> **Pain point:** Groundwater decline and land subsidence are invisible until damage shows. This analyzes observation wells, IoW realtime levels, GNSS subsidence and Mann-Kendall trends.

[English](#english) | [繁體中文](#zh-tw)

**One-line install:** `git clone https://github.com/thorughbred78ai-svg/taiwan-groundwater && cd taiwan-groundwater && cargo run --release → http://127.0.0.1:8908`

![screenshot](docs/screenshot.png)

**Ecosystem:** [Taiwan GIS AI](https://github.com/thorughbred78ai-svg/taiwan-gis-ai) · [Gov Data MCP](https://github.com/thorughbred78ai-svg/taiwan-gov-data-mcp) · [Showcase](https://thorughbred78ai-svg.github.io/)

---

<a id="zh-tw"></a>

# 台灣地下水與地層下陷分析（taiwan-groundwater）

[繁體中文](#繁體中文) | [English](#english)

## 繁體中文

[![License: MIT OR Apache-2.0](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE) [![Release](https://img.shields.io/github/v/release/thorughbred78ai-svg/taiwan-groundwater)](https://github.com/thorughbred78ai-svg/taiwan-groundwater/releases) [![Rust](https://img.shields.io/badge/Rust-axum-orange?logo=rust&logoColor=white)](https://www.rust-lang.org/) [![Taiwan Water Open Series](https://img.shields.io/badge/Taiwan%20Water%20Open%20Series-%237-0e7c9c)](#台灣水資源開放系列)

![主畫面截圖 Screenshot](docs/screenshot.png)

**一行啟動 / Quick start：** `git clone https://github.com/thorughbred78ai-svg/taiwan-groundwater.git && cd taiwan-groundwater && cargo run --release`，然後開啟 <http://127.0.0.1:8908>。預編譯 binary（Linux x86_64）見 [Releases](https://github.com/thorughbred78ai-svg/taiwan-groundwater/releases)。

創作者：HHHuang。授權：MIT（見 LICENSE）。台灣水資源開放系列 #7。

Rust axum 單一服務，彙總經濟部水利署免金鑰開放資料：地下水觀測井目錄（井況 + 年度/歷年水位統計）、IoW 即時地下水位、縣市/地下水區水位距平、地層下陷 GNSS 固定站高程趨勢與累積下陷/下陷速率等值線圖檔目錄，並提供水位序列趨勢檢定（Mann-Kendall + Theil-Sen + 迴歸）與 CSV 下載/匯入。**v2.0.0** 新增 GIS 圖台（MapLibre GL JS OSM/NLSC 底圖、即時井點依即時距平著色、無法判讀灰色標示）、地下水管制區 GWCONARE 第一/二級上圖、地下水申請與核發資訊頁（流程/應備文件/規費/法規/官方連結）與 22 縣市受理機關目錄、GNSS 下陷圖台與水利署下陷開放資料集目錄（11 筆）。下陷趨勢為本工具估計、非官方速率；不假造即時沉陷量；非官方發布，管制範圍以公告地籍地段為準。

## 資料來源（實測）

以下來源於 2026-12-25 實測，免金鑰可取得且品質足夠才串接；未串接者明標原因，不假造資料：

| 來源 | 上游 | 金鑰 | 實測結果（2026-12-25） | 本服務 API |
|---|---|---|---|---|
| 地下水水位觀測井井況 | [data.gov.tw/dataset/32718](https://data.gov.tw/dataset/32718)／`opendata.wra.gov.tw/api/v2/3e86faea-…` | 免 | 200，1,006 口井（934 口未廢站）、20 縣市、11 地下水區；井號尾 8 碼與年度/歷年統計對接（年度 828/830、歷年 999/1,156）。個別列縣市與地址不一致（如首列），已標示 | `GET /api/wells` |
| 地下水水位年度統計 | [data.gov.tw/dataset/22224](https://data.gov.tw/dataset/22224)／`opendata.wra.gov.tw/api/v2/f3ae2889-…` | 免 | 200，僅最新一年（2025 年 830 井）年平均/最高日/最低日水位，平均海水面基準；上游每年覆寫、無逐年序列 | `GET /api/wells` |
| 地下水水位歷年統計 | [data.gov.tw/dataset/32717](https://data.gov.tw/dataset/32717)／`opendata.wra.gov.tw/api/v2/d481a040-…` | 免 | 200，每井一列歷年彙總 1,156 井（歷年年平均日水位、歷年最高/最低、觀測年數），非逐年序列；距平基準 | `GET /api/wells`、`/api/wells/summary` |
| 水利署 IoW 即時地下水位 | `iot.wra.gov.tw/groundwaterlevel/stations`（免驗證） | 免 | 200，782 站最新水位，728 站 1 小時內更新；與井況井號無公開對接鍵，不宣稱逐井配對 | `GET /api/realtime` |
| 水利署地層下陷 GNSS 測站監測資訊 | [data.gov.tw/dataset/36694](https://data.gov.tw/dataset/36694)／`opendata.wra.gov.tw/api/v2/d98a5c3b-…` | 免 | 200，38 站、2011–2025 每日高程 76,970 筆；月平均趨勢估計（Sen 斜率最快約 −5.15 cm/年，雲林秀潭國小 2017–2025）。個別站月平均高程有 >15 cm 跳階（疑設備/基準變更，最大 5.2 m），已標示、排序採 Sen 斜率 | `GET /api/subsidence` |
| 水利署地層下陷累積下陷量等值線 | [data.gov.tw/dataset/58361](https://data.gov.tw/dataset/58361) | 免 | 200，100 個 KML/SHP 圖檔目錄（地區 × 測量期間，如雲林 1992–2024）；公開者為等值線圖檔、非數值表 | `GET /api/subsidence` |
| 水利署地層下陷平均下陷速率等值線 | [data.gov.tw/dataset/58362](https://data.gov.tw/dataset/58362) | 免 | 200，48 個圖檔，2002–2025 年逐年區域平均速率等值線（KML/SHP）；速率值在圖檔內、非即時速率 | `GET /api/subsidence` |
| 地下水管制區 GWCONARE（第一/二級） | `maps.wra.gov.tw` ArcGIS MapServer `gwconare`/`gwconare2`（水利空間資訊服務平台） | 免 | 200，免金鑰 GeoJSON query 可用：第一級圖層 23 共 1 個 MultiPolygon、第二級圖層 24 共 11 個圖形；WMS GetCapabilities（`/arcgis/services/WMS/GIC_WMS/MapServer/WMSServer`）200。圖台幾何簡化約 55 m 僅供概覽，屬性僅地段名/代碼，管制範圍以公告地籍地段為準 | `GET /api/control-areas` |
| 地層下陷 GNSS 測站圖 LASUBSTA（座標） | 同 MapServer 圖層 19 | 免 | 200，42 站座標，以站號對接 38 站 GNSS 趨勢上圖（38/38） | `GET /api/subsidence` |
| 水權資訊網受理機關一覽表 + 22 縣市官網 | `wr.wra.gov.tw/WRTInfoFrontEnd/Apply/ApplyOrg` | 免 | 連結實測 200；22 縣市承辦單位/電話/地址轉錄，縣市官網逐一 HTTP 驗證（嘉義縣官網 TLS 驗證失敗已標示）；申請前請電話確認 | `GET /api/apply` |
| 水利署地層下陷開放資料集目錄 | 水利資料開放平台「地層下陷」主題 | 免 | 共 11 筆；已串接 4 筆（GNSS 監測、GNSS 測站圖、累積/速率等值線目錄），其餘目錄+官方連結 | `GET /api/subsidence/datasets` |
| 地質調查及礦業管理署 InSAR 地表變形 | — | — | **未串接**：公開以調查報告/PDF 為主，未找到免金鑰機器可讀資料集 | — |
| 深層水準樁/磁環分層監測井 | [data.gov.tw/dataset/58335](https://data.gov.tw/dataset/58335)、58339 | 免 | **未串接（本版）**：年度基本資料/監測資訊檔，列入後續擴充 | — |
| MODFLOW 6（USGS，CC0）/FloPy（CC0/BSD） | — | — | 僅參考地下水流與壓密沉陷概念，未內建數值模式；不複製 GPL 程式碼 | — |

上游資料由服務端快取（即時 10 分鐘、年/月資料 6 小時）；抓取失敗回舊快取並標示 `stale`。首次載入需抓取多個上游（GNSS 約 16 MB），可能需十餘秒。

### 判讀邊界（重要）

- **距平** = 最新年度（2025）年平均水位 − 歷年年平均日水位，中位數彙總；|距平| > 5 m 之井視為異常值排除於距平統計並於目錄標示。水位為平均海水面基準高程，不同井地勢不同，跨井比較絕對高程無意義。
- 年度統計僅最新一年、歷年統計為每井彙總，**皆非逐年歷線**；逐年趨勢請以「趨勢檢定」匯入序列，或參考 GNSS 月平均序列。
- GNSS 趨勢為本工具以月平均高程估計（迴歸/Sen/Mann-Kendall），**非水利署官方下陷速率**；季節性、跳階與基準效應會影響估計，跳階站已標示。
- 等值線圖檔期間為**測量年份**（水準檢測/InSAR 等大範圍測量），非即時沉陷速率；圖檔內含速率/下陷量等值線，本工具只提供目錄與下載連結。
- 與抽水量對照：農業/工業/生活用水與水權登記量見系列成員 [taiwan-water-use](https://github.com/thorughbred78ai-svg/taiwan-water-use)（8906）；本工具不硬串抽水量，建議縣市距平與該工具縣市用水量並列判讀。

## 功能

- 總覽：觀測井/年度統計/IoW 即時站/GNSS 測站統計、最快下陷估計（Sen）、縣市距平發散條圖
- 觀測井目錄：縣市/地下水區/井況/關鍵字篩選，井深、井頂高、年平均/最高/最低、歷年平均、距平與異常標示、觀測年數
- 即時水位：IoW 782 站最新水位、1 小時新鮮度、縣市站數與水位中位數
- 縣市變化：縣市/地下水區距平中位數與四分位、井數、井深中位數
- 地層下陷：GNSS 38 站月平均歷線圖、迴歸/Sen/近 3 年斜率、Mann-Kendall p 值、跳階標示；等值線圖檔目錄（類別/地區篩選、KML/SHP 下載）
- 趨勢檢定：使用者 CSV 序列（分組）歷線、平均/最高/最低、Mann-Kendall（雙尾含同值校正）、Theil-Sen 與迴歸斜率；民國年自動換算；個資欄位匯入即捨棄
- CSV 下載：觀測井、縣市彙總、即時水位、GNSS 趨勢、等值線目錄、22 縣市目錄、管制區清單、下陷資料集目錄（UTF-8 BOM，含來源註記列）
- GIS 圖台：MapLibre GL JS OSM/國土測繪中心 EMAP 底圖切換，即時井點依即時距平著色（下降/略降/接近歷年平均/上升/無法判讀）、管制區第一/二級圖層、GNSS 下陷站圖層開關
- 管制區頁：第一/二級可鑿井態樣摘要（地下水管制辦法第 5 條）、官方公告/法規連結、管制區清單 CSV
- 申請與核發頁：興辦→鑿井竣工→水權登記→履勘→公告異議→發狀流程、應備文件、規費（登記 1,200+狀照 500+履勘 500/1,000/1,500）、處理期間、法規與官方連結（逐一驗證）、22 縣市受理機關目錄（單位/電話/地址/官網，可搜尋、CSV 下載）
- 地層下陷圖台：GNSS 38 站依工具估算 Sen 斜率著色上圖（跳階站灰色無法判讀）+ 水利署下陷開放資料集目錄 11 筆
- 資料來源頁：串接狀態、上游筆數、未串接原因

## 語言切換

頁首有 **繁中 / EN** 按鈕，可即時切換繁體中文/English：介面字串、圖表、表格、placeholder 與動態摘要雙語，偏好存 localStorage（`taiwan-groundwater-lang`）。縣市/地下水區有英文對照（選項 value 保留中文）；鄉鎮、井名、測站名為專有名詞，英文介面維持原文（專名允許清單）。

## REST API

```text
GET  /api/health
GET  /api/sources                                            # 來源與串接狀態
GET  /api/wells?county=&zone=&status=active|disused|all&q=&limit=200
GET  /api/wells/summary?group=county|zone                    # 距平中位數彙總
GET  /api/realtime?county=&q=&limit=200                      # IoW 即時地下水位
GET  /api/subsidence                                         # GNSS 趨勢（含座標/圖台分類）+ 等值線目錄
GET  /api/subsidence/datasets                                # 水利署下陷開放資料集目錄（11 筆）
GET  /api/map/wells                                          # GIS 圖台即時井點著色（即時距平分類）
GET  /api/control-areas                                      # GWCONARE 管制區 GeoJSON（第一/二級）
GET  /api/apply                                              # 申請流程/文件/規費/法規/22 縣市目錄
GET  /api/export.csv?dataset=wells|county-summary|realtime|gnss|contours|counties|control-areas|subsidence-datasets
POST /api/import  {"csv":"year,well,level_m\n2015,A,12.4\n2016,A,12.1\n"}
```

範例：[`examples/python.py`](examples/python.py)（Python 標準函式庫）。

## Telegram 查詢與推播範例

[`telegram/`](telegram/) 提供標準函式庫 Python Bot 範例：`/status`、`/wells`、`/realtime`、`/summary`、`/control`、`/apply`、`/subsidence` 指令查詢與即時水位訂閱推播。token 只走環境變數、chat id 白名單，詳見 [telegram/README.md](telegram/README.md)。

## 建置與執行

需求：Rust toolchain、系統 `curl`（上游抓取以 curl 子程序進行，免額外 HTTP 相依）。

```bash
cargo build --release
./target/release/taiwan-groundwater
# 開啟 http://127.0.0.1:8908（PORT 環境變數可改埠，預設綁 127.0.0.1:8908）
cargo test
```

## systemd socket activation（閒置自動停）

程式支援 systemd socket activation（無額外依賴）：由 `taiwan-groundwater.socket`
常駐監聽 `127.0.0.1:8908`，第一個連線進來才喚醒 `taiwan-groundwater.service`
（systemd 以 fd 3 傳入 listening socket，程式偵測 `LISTEN_FDS` 後接手）；
閒置超過 `IDLE_TIMEOUT_SECS` 秒（service 預設 600，設 0 停用）程式自行
以 exit 0 結束（`Restart=on-failure` 不會重啟），socket 仍在，下次連線
再喚醒。直接執行 binary（無 `LISTEN_FDS`）則照常自行 bind。

unit 範例在 [`systemd/`](systemd/)：

```bash
cp systemd/taiwan-groundwater.service systemd/taiwan-groundwater.socket ~/.config/systemd/user/
systemctl --user daemon-reload
systemctl --user disable --now taiwan-groundwater.service   # service 不要 enable
systemctl --user enable --now taiwan-groundwater.socket     # 只 enable socket
curl http://127.0.0.1:8908/                   # 首次連線喚醒
```

## 記憶體分配器

全域分配器採 [mimalloc](https://github.com/microsoft/mimalloc)（feature `mimalloc`，預設啟用）；以 `cargo build --release --no-default-features` 可改回系統分配器。小型服務建議設定環境變數 `MIMALLOC_ARENA_EAGER_COMMIT=0` 與 `MIMALLOC_PURGE_DELAY=0` 降低閒置 RSS（systemd unit 已設定）。

## 台灣水資源開放系列

| 埠 | 專案 | 說明 |
|---|---|---|
| 8888 | [taoyuan-impact](https://github.com/thorughbred78ai-svg/taoyuan-impact) | 桃園災害影響評估 |
| 8899 | [storm-sewer-analyzer](https://github.com/thorughbred78ai-svg/storm-sewer-analyzer) | 雨水下水道分析 |
| 8900 | [river-smart-platform](https://github.com/thorughbred78ai-svg/river-smart-platform) | 河川智慧平台 |
| 8901 | [taiwan-water-data](https://github.com/thorughbred78ai-svg/taiwan-water-data) | 台灣即時水情 API 整合 SDK |
| 8902 | [taiwan-idf](https://github.com/thorughbred78ai-svg/taiwan-idf) | 台灣降雨頻率／IDF 工具 |
| 8903 | [taiwan-water-quality](https://github.com/thorughbred78ai-svg/taiwan-water-quality) | 台灣水質指標 RPI/CTSI 計算 |
| 8904 | [taiwan-1d-hydraulics](https://github.com/thorughbred78ai-svg/taiwan-1d-hydraulics) | 台灣一維水理檢核工具 |
| 8905 | [taiwan-outflow-check](https://github.com/thorughbred78ai-svg/taiwan-outflow-check) | 台灣開發出流檢核工具 |
| 8906 | [taiwan-water-use](https://github.com/thorughbred78ai-svg/taiwan-water-use) | 台灣水權與用水統計 |
| 8907 | [taiwan-flood-impact](https://github.com/thorughbred78ai-svg/taiwan-flood-impact) | 台灣洪水影響評估引擎 |
| 8908 | **taiwan-groundwater（本專案）** | 台灣地下水與地層下陷分析 |

## 限制

- 年度統計僅最新一年、歷年統計為每井彙總，無逐年水位序列；距平為兩者差值，非長期趨勢檢定
- 井況個別列縣市/地址不一致、歷年統計個別極值含哨兵值（−99.99 等已排除）；分層代碼表未公開於詮釋資料
- IoW 即時站與井況井號無公開對接鍵；圖台僅以站名+縣市唯一對接歷年平均計算即時距平（實測 570/782），對接不到/逾 24 小時/無值為「無法判讀」灰色，不代表安全
- 管制區圖形簡化約 55 m 僅供概覽，是否位於管制區以公告地籍地段與受理機關認定為準，不得以圖判定個案
- 申請資訊為非官方整理，流程/文件/規費以法規、2025-11-11 水權登記申請作業指引與受理機關公告為準；受理電話申請前請再確認
- GNSS 趨勢為工具估計非官方速率；跳階站（>15 cm 月跳階）斜率僅供參考，圖台標示無法判讀
- 等值線為圖檔目錄，速率/下陷量數值在 KML/SHP 內，本工具未解析圖檔內容
- 資料著作權歸原提供機關所有；本工具僅供統計查詢參考，行政決策請以主管機關最新公告為準並經專業判斷

---

## English

[![License: MIT OR Apache-2.0](https://img.shields.io/badge/License-MIT-yellow.svg)](LICENSE) [![Release](https://img.shields.io/github/v/release/thorughbred78ai-svg/taiwan-groundwater)](https://github.com/thorughbred78ai-svg/taiwan-groundwater/releases) [![Rust](https://img.shields.io/badge/Rust-axum-orange?logo=rust&logoColor=white)](https://www.rust-lang.org/) [![Taiwan Water Open Series](https://img.shields.io/badge/Taiwan%20Water%20Open%20Series-%237-0e7c9c)](#taiwan-water-open-series)

![Screenshot](docs/screenshot.png)

**Quick start:** `git clone https://github.com/thorughbred78ai-svg/taiwan-groundwater.git && cd taiwan-groundwater && cargo run --release`, then open <http://127.0.0.1:8908>. Prebuilt binary (Linux x86_64) on [Releases](https://github.com/thorughbred78ai-svg/taiwan-groundwater/releases).

Creator: HHHuang. License: MIT OR Apache-2.0 (see LICENSE). Taiwan Water Open Series #7.

A single Rust axum service aggregating key-free WRA open data: groundwater observation-well catalog (profile + annual/historical level statistics), IoW realtime groundwater levels, county/zone level anomalies, land-subsidence GNSS height trends and cumulative/rate contour-map catalog, plus level-series trend tests (Mann-Kendall + Theil-Sen + OLS) and CSV download/import. **v2.0.0** adds a GIS map (MapLibre GL JS OSM/NLSC basemaps, realtime wells coloured by realtime anomaly, unknown shown in grey), Level-1/2 groundwater control areas (GWCONARE) on the map, a groundwater application & issuance guide (process/documents/fees/laws/official links) with a 22-county receiving-authority directory, a GNSS subsidence map, and the WRA subsidence open-dataset catalog (11 datasets). Subsidence trends are this tool's estimates, not official rates; no realtime subsidence is fabricated. Unofficial release; control-area extent follows the announced cadastral sections.

## Data sources (verified live)

Verified on 2026-12-25; only key-free sources of sufficient quality are integrated, and non-integrated sources are labelled with reasons. Nothing is fabricated:

| Source | Upstream | Key | Verified result (2026-12-25) | API |
|---|---|---|---|---|
| Groundwater observation-well profile | [data.gov.tw/dataset/32718](https://data.gov.tw/dataset/32718) / `opendata.wra.gov.tw/api/v2/3e86faea-…` | None | 200, 1,006 wells (934 active), 20 counties, 11 groundwater zones; last 8 chars of the profile ID join to annual/historical stats (828/830 and 999/1,156). A few rows have county/address mismatches, flagged | `GET /api/wells` |
| Groundwater level annual statistics | [data.gov.tw/dataset/22224](https://data.gov.tw/dataset/22224) / `opendata.wra.gov.tw/api/v2/f3ae2889-…` | None | 200, latest year only (830 wells in 2025): annual mean / max daily / min daily level vs mean sea level; overwritten yearly, no yearly series | `GET /api/wells` |
| Groundwater level historical statistics | [data.gov.tw/dataset/32717](https://data.gov.tw/dataset/32717) / `opendata.wra.gov.tw/api/v2/d481a040-…` | None | 200, one summary row per well, 1,156 wells (historical annual-mean daily level, extremes, observation years); anomaly baseline, not a yearly series | `GET /api/wells`, `/api/wells/summary` |
| WRA IoW realtime groundwater level | `iot.wra.gov.tw/groundwaterlevel/stations` (no-auth) | None | 200, 782 stations, 728 updated within 1 h; no public join key to profile well IDs, so no per-well pairing is claimed | `GET /api/realtime` |
| WRA land-subsidence GNSS monitoring | [data.gov.tw/dataset/36694](https://data.gov.tw/dataset/36694) / `opendata.wra.gov.tw/api/v2/d98a5c3b-…` | None | 200, 38 stations, 76,970 daily heights 2011–2025; monthly-mean trend estimates (fastest Sen slope about −5.15 cm/yr, Xiutan Elementary, Yunlin, 2017–2025). Some stations show >15 cm monthly-mean jumps (suspected equipment/datum changes, max 5.2 m), flagged; ranking uses Sen slope | `GET /api/subsidence` |
| WRA cumulative-subsidence contours | [data.gov.tw/dataset/58361](https://data.gov.tw/dataset/58361) | None | 200, catalog of 100 KML/SHP map files (region × survey period, e.g. Yunlin 1992–2024); contour files, not numeric tables | `GET /api/subsidence` |
| WRA mean subsidence-rate contours | [data.gov.tw/dataset/58362](https://data.gov.tw/dataset/58362) | None | 200, 48 files, yearly regional mean-rate contours 2002–2025 (KML/SHP); rate values live inside the files, not realtime rates | `GET /api/subsidence` |
| Groundwater control areas GWCONARE (Level 1/2) | `maps.wra.gov.tw` ArcGIS MapServer `gwconare`/`gwconare2` (WRA GIS platform) | None | 200, key-free GeoJSON query works: Level 1 layer 23 has 1 MultiPolygon, Level 2 layer 24 has 11 features; WMS GetCapabilities (`/arcgis/services/WMS/GIC_WMS/MapServer/WMSServer`) 200. Map geometry simplified to ~55 m for overview; attributes are section name/code only; legal extent is the announced cadastral sections | `GET /api/control-areas` |
| GNSS subsidence station map LASUBSTA (coordinates) | Same MapServer, layer 19 | None | 200, 42 station coordinates, matched by station code to all 38 GNSS trend stations | `GET /api/subsidence` |
| Water Rights Information Network authority directory + 22 county websites | `wr.wra.gov.tw/WRTInfoFrontEnd/Apply/ApplyOrg` | None | Link verified 200; unit/phone/address for 22 counties/cities transcribed, each county website HTTP-checked (Chiayi County TLS failure flagged); confirm by phone before applying | `GET /api/apply` |
| WRA land-subsidence open-dataset catalog | WRA open-data platform, subsidence topic | None | 11 datasets; 4 integrated (GNSS monitoring, GNSS station map, cumulative/rate contour catalogs), the rest catalog + official links | `GET /api/subsidence/datasets` |
| GSMMA InSAR surface deformation | — | — | **Not integrated**: published mainly as reports/PDFs; no key-free machine-readable dataset found | — |
| Deep benchmarks / magnetic-ring wells | [data.gov.tw/dataset/58335](https://data.gov.tw/dataset/58335), 58339 | None | **Not integrated in this version**: annual basic/monitoring files, planned expansion | — |
| MODFLOW 6 (USGS, CC0) / FloPy (CC0/BSD) | — | — | Concept reference for groundwater flow and compaction only; no numerical model built in, no GPL code copied | — |

Upstream responses are cached server-side (realtime 10 min, annual/monthly data 6 h); on fetch failure the stale cache is served and flagged `stale`. First load fetches several upstreams (GNSS about 16 MB) and may take ten-plus seconds.

### Reading bounds (important)

- **Anomaly** = latest-year (2025) annual mean level minus the historical annual-mean daily level, summarized by medians; wells with |anomaly| > 5 m are excluded from anomaly statistics and flagged in the catalog. Levels are elevations vs mean sea level; comparing absolute elevations across wells is meaningless.
- The annual dataset holds only the latest year and the historical dataset is a per-well summary; **neither is a yearly hydrograph**. For yearly trends, import a series under Trend test, or use the GNSS monthly series.
- GNSS trends are this tool's monthly-mean estimates (OLS/Sen/Mann-Kendall), **not official WRA subsidence rates**; seasonality, jumps and reference-frame effects influence them, and jump stations are flagged.
- Contour-file periods are **survey years** (levelling/InSAR areal surveys), not realtime rates; the files contain the rate/subsidence contours, and this tool provides the catalog and download links only.
- Pumping cross-check: agriculture/industry/domestic use and registered water rights are in the series member [taiwan-water-use](https://github.com/thorughbred78ai-svg/taiwan-water-use) (8906); this tool does not hard-wire pumping volumes — read county anomalies alongside that tool's county water use.

## Features

- Overview: well/annual-stats/IoW/GNSS counts, fastest estimated subsidence (Sen), county anomaly diverging bars
- Well catalog: county/zone/status/keyword filters; depth, wellhead elevation, annual mean/max/min, historical mean, anomaly with outlier flags, observation years
- Realtime levels: 782 IoW stations, 1-hour freshness, county station counts and median levels
- County change: county/zone anomaly medians and quartiles, well counts, median depth
- Land subsidence: 38 GNSS stations with monthly hydrographs, OLS/Sen/recent-3y slopes, Mann-Kendall p-values, jump flags; contour-file catalog with kind/region filters and KML/SHP downloads
- Trend test: user CSV series (grouped) with hydrograph, mean/max/min, Mann-Kendall (two-sided, tie-corrected), Theil-Sen and OLS slopes; ROC years converted; personal columns dropped on import
- CSV download: wells, county summary, realtime, GNSS trends, contour catalog, 22-county directory, control-area list, subsidence dataset catalog (UTF-8 BOM with source note rows)
- GIS map: MapLibre GL JS with OSM / NLSC EMAP basemap switch, realtime wells coloured by realtime anomaly (decline/slight/near-mean/rise/unknown), Level-1/2 control-area layers, GNSS subsidence layer toggle
- Control areas page: summary of drillable cases in Level-1/2 areas (Groundwater Control Regulations Art. 5), official announcement/law links, control-area list CSV
- Application & issuance page: development -> drilling/completion -> registration -> inspection -> notice/objections -> issuance, required documents, fees (registration NT$1,200 + certificate NT$500 + inspection NT$500/1,000/1,500), processing time, laws and official links (each verified), searchable 22-county authority directory with CSV download
- Subsidence map: 38 GNSS stations coloured by tool-estimated Sen slope (jump stations grey/unknown) plus the 11-dataset WRA subsidence catalog
- Sources page: integration status, upstream row counts, non-integration reasons

## Language switching

The header **繁中 / EN** button switches Traditional Chinese/English instantly: UI strings, charts, tables, placeholders and dynamic summaries are bilingual, and the preference is stored in localStorage (`taiwan-groundwater-lang`). County/zone names have English labels (option values stay Chinese); town, well and station names are proper nouns and remain in Chinese in the English UI (proper-noun allowlist).

## REST API

```text
GET  /api/health
GET  /api/sources                                            # sources and integration status
GET  /api/wells?county=&zone=&status=active|disused|all&q=&limit=200
GET  /api/wells/summary?group=county|zone                    # median anomaly aggregates
GET  /api/realtime?county=&q=&limit=200                      # IoW realtime groundwater
GET  /api/subsidence                                         # GNSS trends (coords/map category) + contour catalog
GET  /api/subsidence/datasets                                # WRA subsidence open-dataset catalog (11)
GET  /api/map/wells                                          # GIS map realtime well colouring (anomaly categories)
GET  /api/control-areas                                      # GWCONARE control-area GeoJSON (Level 1/2)
GET  /api/apply                                              # process/documents/fees/laws/22-county directory
GET  /api/export.csv?dataset=wells|county-summary|realtime|gnss|contours|counties|control-areas|subsidence-datasets
POST /api/import  {"csv":"year,well,level_m\n2015,A,12.4\n2016,A,12.1\n"}
```

Example: [`examples/python.py`](examples/python.py) (Python standard library).

## Telegram query & push example

[`telegram/`](telegram/) contains a standard-library Python bot example: `/status`, `/wells`, `/realtime`, `/summary`, `/control`, `/apply`, `/subsidence` queries plus realtime-level subscription pushes. Token via environment only, chat-ID allow-list; see [telegram/README.md](telegram/README.md).

## Build and run

Requirements: Rust toolchain and system `curl` (upstream fetches run through a curl subprocess, no extra HTTP dependency).

```bash
cargo build --release
./target/release/taiwan-groundwater
# open http://127.0.0.1:8908 (PORT env var overrides; binds 127.0.0.1:8908 by default)
cargo test
```

## systemd socket activation (idle auto-stop)

The program supports systemd socket activation with no extra dependency:
`taiwan-groundwater.socket` listens on `127.0.0.1:8908` and wakes
`taiwan-groundwater.service` on the first connection (systemd passes the
listening socket as fd 3; the program detects `LISTEN_FDS`). After
`IDLE_TIMEOUT_SECS` idle seconds (600 in the unit, 0 disables) the program
exits 0 (`Restart=on-failure` does not restart it); the socket stays and
the next connection wakes it again. Running the binary directly (no
`LISTEN_FDS`) binds normally.

Unit examples are in [`systemd/`](systemd/):

```bash
cp systemd/taiwan-groundwater.service systemd/taiwan-groundwater.socket ~/.config/systemd/user/
systemctl --user daemon-reload
systemctl --user disable --now taiwan-groundwater.service   # do not enable the service
systemctl --user enable --now taiwan-groundwater.socket     # enable only the socket
curl http://127.0.0.1:8908/                   # first connection wakes it
```

## Memory allocator

The global allocator is [mimalloc](https://github.com/microsoft/mimalloc) (feature `mimalloc`, on by default); build with `cargo build --release --no-default-features` for the system allocator. For small services, `MIMALLOC_ARENA_EAGER_COMMIT=0` and `MIMALLOC_PURGE_DELAY=0` reduce idle RSS (already set in the systemd unit).

## Taiwan Water Open Series

| Port | Project | Description |
|---|---|---|
| 8888 | [taoyuan-impact](https://github.com/thorughbred78ai-svg/taoyuan-impact) | Taoyuan disaster impact assessment |
| 8899 | [storm-sewer-analyzer](https://github.com/thorughbred78ai-svg/storm-sewer-analyzer) | Storm-sewer analysis |
| 8900 | [river-smart-platform](https://github.com/thorughbred78ai-svg/river-smart-platform) | River smart platform |
| 8901 | [taiwan-water-data](https://github.com/thorughbred78ai-svg/taiwan-water-data) | Taiwan realtime water data API SDK |
| 8902 | [taiwan-idf](https://github.com/thorughbred78ai-svg/taiwan-idf) | Taiwan rainfall frequency / IDF tool |
| 8903 | [taiwan-water-quality](https://github.com/thorughbred78ai-svg/taiwan-water-quality) | Taiwan water-quality RPI/CTSI calculator |
| 8904 | [taiwan-1d-hydraulics](https://github.com/thorughbred78ai-svg/taiwan-1d-hydraulics) | Taiwan 1D hydraulics checker |
| 8905 | [taiwan-outflow-check](https://github.com/thorughbred78ai-svg/taiwan-outflow-check) | Taiwan development outflow checker |
| 8906 | [taiwan-water-use](https://github.com/thorughbred78ai-svg/taiwan-water-use) | Taiwan water rights & water use statistics |
| 8907 | [taiwan-flood-impact](https://github.com/thorughbred78ai-svg/taiwan-flood-impact) | Taiwan flood impact assessment engine |
| 8908 | **taiwan-groundwater (this project)** | Taiwan groundwater & land-subsidence analysis |

## Limitations

- Annual statistics hold only the latest year and historical statistics are per-well summaries; there is no yearly level series, and the anomaly is a difference of the two, not a long-term trend test
- A few profile rows have county/address mismatches; some historical extremes carry sentinel values (−99.99 etc., excluded); no layer-code table is published in the metadata
- IoW realtime stations have no public join key to profile well IDs; the map joins historical means only on a unique name+county match (570/782 verified), and unmatched/stale/missing readings are grey 'unknown', not safe
- Control-area geometry is simplified (~55 m) for overview; whether a parcel is inside follows the announced cadastral sections and the receiving authority, never this map
- The application guide is an unofficial summary; process/documents/fees follow the laws, the 2025-11-11 registration guideline and authority announcements; confirm phone numbers before applying
- GNSS trends are tool estimates, not official rates; jump stations (>15 cm monthly jump) slopes are indicative only and shown as unknown on the map
- Contours are a file catalog; rate/subsidence values inside the KML/SHP files are not parsed by this tool
- Data copyright belongs to the providing agencies; for statistical reference only, administrative decisions must follow the latest official announcements and professional judgment

<!-- related-projects -->
## AI Agent / Skill / MCP

AI Agent 使用說明見 [SKILL.md](SKILL.md)（用途、觸發時機、端點表、curl 範例、限制與安全）；完整 API 說明見 [docs/API.md](docs/API.md)；MCP 調用方式（本 repo 未內建 MCP server，以 HTTP 呼叫或通用 wrapper 映射）見 [mcp/README.md](mcp/README.md)。服務本機位址 `http://127.0.0.1:8908`，呼叫前先 `curl http://127.0.0.1:8908/api/health`。

For AI agents: see [SKILL.md](SKILL.md), [docs/API.md](docs/API.md), and [mcp/README.md](mcp/README.md) (no built-in MCP server; call the local HTTP API at `http://127.0.0.1:8908` or map it with a generic wrapper).

## 相關專案 / Related projects

- 台灣水資源開放系列入口 / Taiwan Water Open Series portal: https://github.com/thorughbred78ai-svg/taiwan-water-open-series
- 全部公開專案 / All public projects: https://github.com/thorughbred78ai-svg?tab=repositories
- 創作者 / Creator: HHHuang（MIT License）

## 地圖引擎 / Map engine

- 繁體中文：互動地圖使用 MapLibre GL JS 4.7.1 與 OpenFreeMap 向量圖磚（OpenStreetMap 資料）；NLSC 臺灣通用電子地圖與 WMS 疊圖仍可切換。縮放、拖曳、popup 與搜尋行為維持不變；無資料或無法判讀時不標示安全。
- English: Interactive maps use MapLibre GL JS 4.7.1 with OpenFreeMap vector tiles (OpenStreetMap data); NLSC e-Map raster and WMS overlays remain switchable. Zoom, pan, popups and search are preserved; missing or cannot-judge data is never shown as safe.

## Bind address / 綁定位址

By default the server binds `127.0.0.1` on its default port. Set `PORT` to change the port, or `BIND_ADDR=host:port` to override the full bind address (e.g. `BIND_ADDR=127.0.0.1:9000`). If the address is already in use, the program prints an error and exits non-zero. Binding a non-loopback address exposes the service to your network — do so only intentionally.

預設綁定 `127.0.0.1` 與預設埠。可用 `PORT` 改埠，或以 `BIND_ADDR=host:port` 覆寫完整綁定位址（例如 `BIND_ADDR=127.0.0.1:9000`）。位址已被占用時，程式會印出錯誤並以非零狀態退出。綁定非 loopback 位址會將服務暴露於網路，請僅在有意為之時使用。

## STAC 目錄 / STAC catalog

- `GET /stac` — STAC 1.0.0 Catalog（core + collections，不宣稱 item-search）
- `GET /stac/collections`、`GET /stac/collections/{id}`、`GET /stac/collections/{id}/items`
- Collections（9）：觀測井井況、年度統計、歷年統計、IoW 即時水位、GNSS 下陷監測、累積/速率等值線目錄、地下水管制區第一/二級。時間範圍上游未知，標 `cannot_judge`、item `datetime: null`，不假造、不代表安全。管制區幾何簡化僅供概覽，範圍以公告地籍為準。

STAC 1.0.0 catalog (core + collections only, no item-search claim) over 9 datasets: well registry, annual/historical statistics, IoW realtime levels, GNSS subsidence, contour catalogs and level-1/2 control areas. Unknown temporal extent is `cannot_judge` with `datetime: null` — never fabricated, never means safe.

---

## Offline behaviour / 離線行為

- 繁體中文：本機服務可離線啟動，但前端 CDN 資源與地圖圖磚需連網，離線時地圖可能空白、部分前端功能不可用；上游即時資料亦需連線至官方來源，斷網或來源失敗時資料無法更新、可能缺漏或過期，不得視為即時狀態或安全結論（無法判讀不等於安全）。本套未提供 service worker 離線快取。
- English: The local service starts offline, but CDN assets and map tiles need connectivity, so offline the map may be blank and some front-end features unavailable; upstream realtime data also requires reaching the official sources, and when the network or a source fails the data cannot update and may be missing or stale — never treat it as live state or a safety conclusion (cannot-judge is not safe). No service-worker offline cache is provided.

## Batch A flagship parity / 旗艦比照改版 (2026-12-31, unreleased / 未發布)

- 日夜主題：Primer 色票 + Linear 字體/圓角/陰影，右下角切換鈕（附加 CSS/JS，
  不改原版面結構與操作），localStorage `hhhuang-theme`，預設跟隨系統。
  Day/night Primer+Linear theme via additive CSS/JS; original layout/operations unchanged.
- 六語 UI（部分翻譯）：繁體中文/English/日本語/한국어/Français/Deutsch，
  僅 AI 狀態卡與主要文案；未譯內容維持繁中/英文並如實標示。README 另有
  ja/ko/fr/de 摘要存根（非全文）。Six-language UI is partial, labelled honestly.
- 本機 AI 狀態卡：`GET /api/ai/status`、`POST /api/ai/start|stop`（僅切換本服務
  AI 閘門，不啟停共用 Ollama）；負載/溫度自動降載（≥85°C 小模型、≥90°C 延後
  推論且不升級雲端）；讀不到負載/溫度 = `cannot_judge`，不代表閒置/安全。
  AI 輸出需專家最終判斷，不取代專業判斷。
- 證據/PMTiles 標示：`GET /api/evidence` 公布證據類別（observed/satellite/
  model/registry/statistics/cannot_judge）；本套為 GIS 相關，PMTiles 單檔圖磚尚未整合，明示 cannot_judge 不假造，既有圖層維持原狀。
- 離線行為：本機服務（127.0.0.1:8908）可離線啟動；CDN/圖磚/上游即時資料
  需連網，斷網時可能空白、缺漏或過期，不得視為即時或安全結論
  （cannot_judge ≠ 安全）。未提供 service worker（除非本套另有說明）。
  Offline: local service starts offline; CDN/tiles/upstream data need connectivity.
- 截圖：docs/screenshot.png 存在，但為改版前擷取、本批未重拍，日夜主題外觀以實機為準（缺口如實）。
- 授權/作者：MIT · HHHuang。無密鑰、無個資；金鑰一律由使用者本機填入。
