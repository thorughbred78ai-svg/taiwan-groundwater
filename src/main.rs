// 台灣地下水與地層下陷分析 / Taiwan Groundwater & Land-Subsidence Analysis
// Creator: HHHuang. License: MIT. Taiwan Water Open Series #7 (port 8908).
//
// 資料來源（2026-12-25 實測，免金鑰；只串接實測可得者，未串接者明標）：
//   - 地下水水位觀測井井況（data.gov.tw 32718 / opendata.wra.gov.tw）：
//     1,006 口井（縣市/鄉鎮/地下水區/分層/井深/井頂高/TWD97 座標/廢站日）。
//     井號長格式尾 8 碼與年度/歷年統計井號對接（實測年度 828/830、
//     歷年 999/1,156 可對接）。個別列縣市與地址不一致（如首列），已標示。
//   - 地下水水位年度統計（data.gov.tw 22224）：僅最新一年（實測 2025 年
//     830 井）年平均/最高日/最低日水位（公尺，平均海水面基準）；上游每年
//     更新覆寫，無逐年序列，故不宣稱逐年歷線。
//   - 地下水水位歷年統計（data.gov.tw 32717）：每井一列歷年彙總（歷年年
//     平均日水位、歷年最高/最低、觀測年數），非逐年序列。
//   - 水利署 IoW 即時地下水位（iot.wra.gov.tw/groundwaterlevel/stations，
//     免驗證）：782 站最新水位（實測最新測值約 10 分鐘內）。
//   - 水利署地層下陷 GNSS 測站監測資訊（data.gov.tw 36694）：38 站、
//     2011-2025 每日高程 76,970 筆；本工具以月平均做線性迴歸與
//     Mann-Kendall 趨勢估計，明標為本工具估計、非官方下陷速率。
//   - 水利署地層下陷累積下陷量/平均下陷速率等值線（data.gov.tw 58361/
//     58362）：公開者為 KML/SHP 等值線圖檔目錄（累積 100 檔、速率 48 檔，
//     速率涵蓋 2002-2025 年），非數值表；本工具呈現目錄與下載連結，
//     註明地區與測量期間，不假造即時沉陷速率。
// v2.0.0 新增（2026-12-25 實測，免金鑰）：
//   - GIS 圖台：IoW 井點即時著色（與井況歷年平均以「站名+縣市」唯一
//     對接才算即時距平；對接不到/過期/無值 = 無法判讀灰色，不顯示安全）。
//   - 地下水管制區 GWCONARE：水利署 maps.wra.gov.tw ArcGIS MapServer
//     gwconare（第一級，圖層 23，1 個 MultiPolygon）/gwconare2（第二級，
//     圖層 24，11 個）免金鑰 GeoJSON query 可用；WMS GetCapabilities
//     （/arcgis/services/WMS/GIC_WMS/MapServer/WMSServer）200。圖台幾何以
//     maxAllowableOffset=0.0005 簡化（約 55 m），僅供概覽，管制範圍以
//     公告地籍地段為準。屬性僅地段名/代碼，無縣市欄位，不假造歸屬。
//   - GNSS 站座標：同 MapServer LASUBSTA（圖層 19，42 站）以站號後綴
//     對接 38 站趨勢上圖；下陷速率為本工具估算、非官方速率。
//   - 申請/核發資訊與 22 縣市受理機關目錄：流程/文件/規費依水利法、
//     地下水管制辦法、水權登記收費標準與 2025-11-11 水權登記申請作業
//     指引；受理單位/電話/地址轉錄自水權資訊網申辦受理機關一覽表
//     （2026-12-25 連結實測），縣市官網逐一 HTTP 驗證（嘉義縣官網 TLS
//     設定較舊，標準驗證失敗，已標示）。電話撥打前請再確認。
// 未串接（明標，不假造）：
//   - 地質調查及礦業管理署 InSAR 成果：公開以報告/PDF 為主，未找到免金鑰
//     機器可讀資料集。
//   - 深層水準樁（58335/58339）/磁環分層監測井：僅年度基本資料與監測
//     資訊檔，本版未串接。
//   - MODFLOW 6（USGS，CC0）/FloPy（CC0/BSD）僅參考地下水流與壓密沉陷
//     概念，未內建數值模式；不複製 GPL 程式碼。
//
// 上游抓取以系統 curl 子程序進行（與同系列專案一致，免額外 HTTP 相依）；
// 即時資料快取 10 分鐘、年/月資料快取 6 小時，抓取失敗回舊快取並標 stale。

#[cfg(feature = "mimalloc")]
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

use axum::{
    extract::{Query, State},
    http::{header, StatusCode},
    response::{Html, IntoResponse, Json, Response},
    routing::{get, post},
    Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const INDEX: &str = include_str!("index.html");
const TTL_REALTIME: u64 = 600;
const TTL_SLOW: u64 = 6 * 3600;

const URL_WELLS: &str =
    "https://opendata.wra.gov.tw/api/v2/3e86faea-e94a-4a91-a870-852d73e83c3d?format=JSON&size=100000";
const URL_ANNUAL: &str =
    "https://opendata.wra.gov.tw/api/v2/f3ae2889-ccaf-45a3-a546-0edd8d9fd2da?format=JSON&size=100000";
const URL_HIST: &str =
    "https://opendata.wra.gov.tw/api/v2/d481a040-9603-4450-934e-93c658eaf587?format=JSON&size=100000";
const URL_IOW: &str = "https://iot.wra.gov.tw/groundwaterlevel/stations";
const URL_GNSS: &str =
    "https://opendata.wra.gov.tw/api/v2/d98a5c3b-7e65-4aa2-996c-97215c6074bf?format=JSON&size=100000";
const URL_CONTOUR_CUM: &str =
    "https://opendata.wra.gov.tw/api/v2/7e6172b9-b67d-4c71-b2e1-15f42dbd9b53?format=JSON&size=100000";
const URL_CONTOUR_RATE: &str =
    "https://opendata.wra.gov.tw/api/v2/86e3f3be-71ac-4ac2-aab0-e57f429a4dd0?format=JSON&size=100000";
// WRA GIS MapServer (maps.wra.gov.tw), no key, verified 2026-12-25.
// gwconare = Level-1 groundwater control area (layer 23, 1 MultiPolygon),
// gwconare2 = Level-2 (layer 24, 11 features), LASUBSTA = GNSS stations
// (layer 19, 42 points). Geometry generalized to ~55 m for map overview;
// the legally binding extent is the announced cadastral sections.
const URL_GWCONARE1: &str = "https://maps.wra.gov.tw/arcgis/rest/services/WMS/GIC_WMS/MapServer/23/query?where=1%3D1&outFields=TOWN,SCNAME,LDCODE,SCNO&returnGeometry=true&outSR=4326&maxAllowableOffset=0.0005&geometryPrecision=5&f=geojson";
const URL_GWCONARE2: &str = "https://maps.wra.gov.tw/arcgis/rest/services/WMS/GIC_WMS/MapServer/24/query?where=1%3D1&outFields=TOWN,SCNAME,LDCODE,SCNO&returnGeometry=true&outSR=4326&maxAllowableOffset=0.0005&geometryPrecision=5&f=geojson";
const URL_LASUBSTA: &str = "https://maps.wra.gov.tw/arcgis/rest/services/WMS/GIC_WMS/MapServer/19/query?where=1%3D1&outFields=ST_NO,ST_NAME,COUN_NAME,TOWN_NAME,OPERATE&returnGeometry=true&outSR=4326&f=geojson";
const URL_GIC_WMS: &str =
    "https://maps.wra.gov.tw/arcgis/services/WMS/GIC_WMS/MapServer/WMSServer";

#[derive(Clone)]
struct App {
    cache: Arc<Mutex<HashMap<String, (Instant, String)>>>,
}

// ---------- upstream fetch (curl subprocess, cached) ----------

async fn curl_text(url: &str) -> Result<String, String> {
    // One retry: the WRA open-data host occasionally drops large responses.
    match curl_once(url).await {
        Ok(body) => Ok(body),
        Err(_) => curl_once(url).await,
    }
}

async fn curl_once(url: &str) -> Result<String, String> {
    let out = tokio::process::Command::new("curl")
        .args([
            "-sL",
            "-m",
            "90",
            "-A",
            "taiwan-groundwater/2.0 (+https://github.com/thorughbred78ai-svg/taiwan-groundwater)",
            url,
        ])
        .output()
        .await
        .map_err(|e| format!("curl spawn failed: {e}"))?;
    if out.stdout.is_empty() {
        return Err(format!(
            "upstream empty response (curl exit {:?})",
            out.status.code()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Returns (body, stale, cache_age_secs).
async fn fetch_cached(app: &App, url: &str, ttl: u64) -> Result<(String, bool, u64), String> {
    {
        let cache = app.cache.lock().unwrap();
        if let Some((at, body)) = cache.get(url) {
            let age = at.elapsed().as_secs();
            if age < ttl {
                return Ok((body.clone(), false, age));
            }
        }
    }
    match curl_text(url).await {
        Ok(body) => {
            app.cache
                .lock()
                .unwrap()
                .insert(url.to_string(), (Instant::now(), body.clone()));
            Ok((body, false, 0))
        }
        Err(e) => {
            let cache = app.cache.lock().unwrap();
            if let Some((at, body)) = cache.get(url) {
                Ok((body.clone(), true, at.elapsed().as_secs()))
            } else {
                Err(e)
            }
        }
    }
}

async fn fetch_json_array(app: &App, url: &str, ttl: u64) -> Result<(Vec<Value>, bool), String> {
    // Validate before trusting the cache: an upstream error page must not
    // poison the cache for the whole TTL. On a bad body, evict and refetch.
    for attempt in 0..2 {
        let (body, stale, _) = fetch_cached(app, url, ttl).await?;
        match serde_json::from_str::<Value>(&body) {
            Ok(Value::Array(v)) => return Ok((v, stale)),
            Ok(Value::Object(ref o)) if o.contains_key("message") => {
                return Ok((Vec::new(), stale))
            }
            _ => {
                app.cache.lock().unwrap().remove(url);
                if attempt == 1 {
                    return Err("upstream response is not a JSON array".to_string());
                }
            }
        }
    }
    unreachable!()
}

async fn fetch_geojson(app: &App, url: &str, ttl: u64) -> Result<(Value, bool), String> {
    for attempt in 0..2 {
        let (body, stale, _) = fetch_cached(app, url, ttl).await?;
        match serde_json::from_str::<Value>(&body) {
            Ok(v) if v["type"] == json!("FeatureCollection") => return Ok((v, stale)),
            _ => {
                app.cache.lock().unwrap().remove(url);
                if attempt == 1 {
                    return Err("upstream response is not GeoJSON FeatureCollection".to_string());
                }
            }
        }
    }
    unreachable!()
}

fn err_json(status: StatusCode, msg: &str) -> Response {
    (status, Json(json!({ "error": msg }))).into_response()
}

fn fnum(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse::<f64>().ok(),
        _ => None,
    }
}

/// Like fnum but treats sentinel -99.99 / 9999-style placeholders as missing.
fn fnum_clean(v: &Value) -> Option<f64> {
    let x = fnum(v)?;
    if x <= -99.0 || x >= 9999.0 {
        None
    } else {
        Some(x)
    }
}

fn sfield(v: &Value, key: &str) -> String {
    v[key].as_str().unwrap_or("").trim().to_string()
}

fn round(x: f64, digits: i32) -> f64 {
    let m = 10f64.powi(digits);
    (x * m).round() / m
}

fn opt_round(x: Option<f64>, digits: i32) -> Value {
    match x {
        Some(v) if v.is_finite() => json!(round(v, digits)),
        _ => Value::Null,
    }
}

// ---------- statistics (unit-tested) ----------

fn median(mut xs: Vec<f64>) -> Option<f64> {
    xs.retain(|x| x.is_finite());
    if xs.is_empty() {
        return None;
    }
    xs.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = xs.len();
    Some(if n % 2 == 1 {
        xs[n / 2]
    } else {
        (xs[n / 2 - 1] + xs[n / 2]) / 2.0
    })
}

fn quantile(sorted: &[f64], q: f64) -> Option<f64> {
    if sorted.is_empty() {
        return None;
    }
    let pos = q * (sorted.len() - 1) as f64;
    let lo = pos.floor() as usize;
    let hi = pos.ceil() as usize;
    Some(sorted[lo] + (sorted[hi] - sorted[lo]) * (pos - lo as f64))
}

/// Ordinary least squares: returns (slope, intercept, r).
fn linregress(xs: &[f64], ys: &[f64]) -> Option<(f64, f64, f64)> {
    let n = xs.len();
    if n < 2 || n != ys.len() {
        return None;
    }
    let mx = xs.iter().sum::<f64>() / n as f64;
    let my = ys.iter().sum::<f64>() / n as f64;
    let mut sxx = 0.0;
    let mut sxy = 0.0;
    let mut syy = 0.0;
    for i in 0..n {
        sxx += (xs[i] - mx) * (xs[i] - mx);
        sxy += (xs[i] - mx) * (ys[i] - my);
        syy += (ys[i] - my) * (ys[i] - my);
    }
    if sxx == 0.0 {
        return None;
    }
    let slope = sxy / sxx;
    let intercept = my - slope * mx;
    let r = if syy > 0.0 {
        sxy / (sxx.sqrt() * syy.sqrt())
    } else {
        0.0
    };
    Some((slope, intercept, r))
}

/// Error function approximation (Abramowitz & Stegun 7.1.26, |eps| < 1.5e-7).
fn erf(x: f64) -> f64 {
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    let x = x.abs();
    let t = 1.0 / (1.0 + 0.3275911 * x);
    let y = 1.0
        - (((((1.061405429 * t - 1.453152027) * t) + 1.421413741) * t - 0.284496736) * t
            + 0.254829592)
            * t
            * (-x * x).exp();
    sign * y
}

fn norm_cdf(z: f64) -> f64 {
    0.5 * (1.0 + erf(z / std::f64::consts::SQRT_2))
}

/// Mann-Kendall trend test with tie correction.
/// Returns (S, Z, two-sided p). Series assumed ordered by time.
fn mann_kendall(ys: &[f64]) -> Option<(i64, f64, f64)> {
    let n = ys.len();
    if n < 3 {
        return None;
    }
    let mut s: i64 = 0;
    for i in 0..n {
        for j in (i + 1)..n {
            let d = ys[j] - ys[i];
            if d > 0.0 {
                s += 1;
            } else if d < 0.0 {
                s -= 1;
            }
        }
    }
    // tie correction
    let mut sorted = ys.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let mut tie_term = 0.0f64;
    let mut run = 1usize;
    for i in 1..=n {
        if i < n && sorted[i] == sorted[i - 1] {
            run += 1;
        } else {
            if run > 1 {
                let t = run as f64;
                tie_term += t * (t - 1.0) * (2.0 * t + 5.0);
            }
            run = 1;
        }
    }
    let nf = n as f64;
    let var_s = (nf * (nf - 1.0) * (2.0 * nf + 5.0) - tie_term) / 18.0;
    if var_s <= 0.0 {
        return Some((s, 0.0, 1.0));
    }
    let z = if s > 0 {
        (s as f64 - 1.0) / var_s.sqrt()
    } else if s < 0 {
        (s as f64 + 1.0) / var_s.sqrt()
    } else {
        0.0
    };
    let p = 2.0 * (1.0 - norm_cdf(z.abs()));
    Some((s, z, p.clamp(0.0, 1.0)))
}

/// Theil-Sen slope: median of pairwise slopes.
fn sen_slope(xs: &[f64], ys: &[f64]) -> Option<f64> {
    let n = xs.len();
    if n < 2 || n != ys.len() {
        return None;
    }
    let mut slopes = Vec::new();
    for i in 0..n {
        for j in (i + 1)..n {
            let dx = xs[j] - xs[i];
            if dx != 0.0 {
                slopes.push((ys[j] - ys[i]) / dx);
            }
        }
    }
    median(slopes)
}

/// Trend summary JSON for a time series (x in decimal years).
fn trend_json(xs: &[f64], ys: &[f64]) -> Value {
    let n = ys.len();
    let (slope, _intercept, r) = linregress(xs, ys).unwrap_or((f64::NAN, f64::NAN, f64::NAN));
    let mk = mann_kendall(ys);
    let sen = sen_slope(xs, ys);
    let mean = if n > 0 {
        Some(ys.iter().sum::<f64>() / n as f64)
    } else {
        None
    };
    let verdict = match mk {
        Some((_, z, p)) if p < 0.05 && z > 0.0 => "increasing",
        Some((_, z, p)) if p < 0.05 && z < 0.0 => "decreasing",
        Some(_) => "no-significant-trend",
        None => "insufficient-data",
    };
    json!({
        "n": n,
        "mean": opt_round(mean, 4),
        "min": opt_round(ys.iter().cloned().fold(None, |a: Option<f64>, b| Some(a.map_or(b, |v| v.min(b)))), 4),
        "max": opt_round(ys.iter().cloned().fold(None, |a: Option<f64>, b| Some(a.map_or(b, |v| v.max(b)))), 4),
        "ols_slope_per_year": opt_round(if slope.is_finite() { Some(slope) } else { None }, 5),
        "ols_r": opt_round(if r.is_finite() { Some(r) } else { None }, 4),
        "sen_slope_per_year": opt_round(sen, 5),
        "mk_s": mk.map(|(s, _, _)| s),
        "mk_z": opt_round(mk.map(|(_, z, _)| z), 3),
        "mk_p": opt_round(mk.map(|(_, _, p)| p), 4),
        "verdict": verdict,
    })
}

// ---------- time helpers ----------

fn now_epoch() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// ISO8601 "2026-12-25T11:00:00+08:00" (or without offset, treated as +08:00) -> epoch.
fn parse_iso8601_epoch(s: &str) -> Option<i64> {
    let d: Vec<i64> = s.get(0..10)?.split('-').filter_map(|x| x.parse().ok()).collect();
    let t: Vec<i64> = s.get(11..19)?.split(':').filter_map(|x| x.parse().ok()).collect();
    if d.len() != 3 || t.len() != 3 {
        return None;
    }
    Some(days_from_civil(d[0], d[1], d[2]) * 86400 + t[0] * 3600 + t[1] * 60 + t[2] - 8 * 3600)
}

fn is_fresh(ts: &str, within_secs: i64) -> bool {
    parse_iso8601_epoch(ts)
        .map(|e| {
            let diff = now_epoch() - e;
            diff < within_secs && diff > -within_secs
        })
        .unwrap_or(false)
}

/// Normalize county name: strip 臺灣省/福建省 prefixes from IoW names.
fn normalize_county(name: &str) -> String {
    name.trim()
        .strip_prefix("臺灣省")
        .or_else(|| name.trim().strip_prefix("福建省"))
        .unwrap_or(name.trim())
        .to_string()
}

// ---------- wells: profile + annual + historical ----------

struct WellData {
    wells: Vec<Value>,
    annual_year: Option<i64>,
    annual_rows: usize,
    hist_rows: usize,
    profile_rows: usize,
    annual_joined: usize,
    stale: bool,
}

async fn load_wells(app: &App) -> Result<WellData, String> {
    let (profile_r, annual_r, hist_r) = tokio::join!(
        fetch_json_array(app, URL_WELLS, TTL_SLOW),
        fetch_json_array(app, URL_ANNUAL, TTL_SLOW),
        fetch_json_array(app, URL_HIST, TTL_SLOW)
    );
    let (profile, s1) = profile_r?;
    let (annual, s2) = annual_r?;
    let (hist, s3) = hist_r?;

    let annual_by_id: HashMap<String, &Value> = annual
        .iter()
        .map(|r| (sfield(r, "wellidentifier"), r))
        .collect();
    let hist_by_id: HashMap<String, &Value> =
        hist.iter().map(|r| (sfield(r, "wellidentifier"), r)).collect();
    let annual_year = annual
        .iter()
        .filter_map(|r| sfield(r, "year").parse::<i64>().ok())
        .max();

    let mut annual_joined = 0usize;
    let mut wells = Vec::new();
    for w in &profile {
        let long_id = sfield(w, "wellidentifier");
        // Long profile id ends with the 8-char id used by annual/hist datasets.
        let short_id = if long_id.len() > 8 {
            long_id[long_id.len() - 8..].to_string()
        } else {
            long_id.clone()
        };
        let a = annual_by_id.get(&short_id);
        let h = hist_by_id.get(&short_id);
        if a.is_some() {
            annual_joined += 1;
        }
        let annual_avg = a.and_then(|r| fnum_clean(&r["annualaveragewaterlevel"]));
        let hist_avg = h.and_then(|r| fnum_clean(&r["annualaveragedailywaterlevel"]));
        let anomaly = match (annual_avg, hist_avg) {
            (Some(x), Some(y)) => Some(x - y),
            _ => None,
        };
        let disuse = sfield(w, "disusedate");
        let active = disuse.starts_with("9999") || disuse.is_empty();
        let twd97: Vec<f64> = sfield(w, "locationbytwd97")
            .split_whitespace()
            .filter_map(|x| x.parse().ok())
            .collect();
        wells.push(json!({
            "well_id": short_id,
            "profile_id": long_id,
            "name": sfield(w, "wellname"),
            "county": normalize_county(&sfield(w, "countyname")),
            "town": sfield(w, "townname"),
            "zone": sfield(w, "groundwaterzone"),
            "layer": sfield(w, "layerattribute"),
            "depth_m": opt_round(fnum_clean(&w["welldepth"]), 2),
            "well_elevation_m": opt_round(fnum_clean(&w["wellelevation"]), 3),
            "ground_height_m": opt_round(fnum_clean(&w["groundheight"]), 3),
            "twd97_x": twd97.first().map(|v| json!(round(*v, 1))),
            "twd97_y": twd97.get(1).map(|v| json!(round(*v, 1))),
            "established": sfield(w, "establishdate"),
            "disused": if active { Value::Null } else { json!(disuse) },
            "active": active,
            "annual_avg_m": opt_round(annual_avg, 3),
            "annual_max_daily_m": opt_round(a.and_then(|r| fnum_clean(&r["annualmaximumdailywaterlevel"])), 3),
            "annual_min_daily_m": opt_round(a.and_then(|r| fnum_clean(&r["annualminimumdailywaterlevel"])), 3),
            "annual_max_date": a.map(|r| sfield(r, "annualoccurreddateofmaximumdailywaterlevel")),
            "annual_min_date": a.map(|r| sfield(r, "annualoccurreddateofminimumdailywaterlevel")),
            "hist_avg_m": opt_round(hist_avg, 3),
            "hist_highest_annual_avg_m": opt_round(h.and_then(|r| fnum_clean(&r["highestannualaveragedailywaterlevel"])), 3),
            "hist_lowest_annual_avg_m": opt_round(h.and_then(|r| fnum_clean(&r["lowestannualaveragedailywaterlevel"])), 3),
            "hist_highest_moment_m": opt_round(h.and_then(|r| fnum_clean(&r["highestannualmomentwaterlevel"])), 3),
            "hist_lowest_moment_m": opt_round(h.and_then(|r| fnum_clean(&r["lowestannualmomentwaterlevel"])), 3),
            "obs_years": h.and_then(|r| sfield(r, "yearsofobservation").parse::<i64>().ok()),
            "complete_obs_years": h.and_then(|r| sfield(r, "yearsofcompleteobservation").parse::<i64>().ok()),
            "anomaly_m": opt_round(anomaly, 3),
            "anomaly_outlier": anomaly.map(|v| v.abs() > 5.0).unwrap_or(false),
        }));
    }
    wells.sort_by(|x, y| {
        let kx = (
            x["county"].as_str().unwrap_or("").to_string(),
            x["name"].as_str().unwrap_or("").to_string(),
        );
        let ky = (
            y["county"].as_str().unwrap_or("").to_string(),
            y["name"].as_str().unwrap_or("").to_string(),
        );
        kx.cmp(&ky)
    });
    Ok(WellData {
        wells,
        annual_year,
        annual_rows: annual.len(),
        hist_rows: hist.len(),
        profile_rows: profile.len(),
        annual_joined,
        stale: s1 || s2 || s3,
    })
}

#[derive(Deserialize)]
struct WellsQ {
    county: Option<String>,
    zone: Option<String>,
    q: Option<String>,
    status: Option<String>,
    limit: Option<usize>,
}

async fn wells_api(State(app): State<App>, Query(p): Query<WellsQ>) -> Response {
    let data = match load_wells(&app).await {
        Ok(d) => d,
        Err(e) => return err_json(StatusCode::BAD_GATEWAY, &format!("upstream fetch failed: {e}")),
    };
    let county = p.county.clone().unwrap_or_default();
    let zone = p.zone.clone().unwrap_or_default();
    let q = p.q.clone().unwrap_or_default().trim().to_string();
    let status = p.status.clone().unwrap_or_else(|| "all".to_string());
    let mut counties: Vec<String> = data
        .wells
        .iter()
        .filter_map(|w| w["county"].as_str().map(|s| s.to_string()))
        .filter(|s| !s.is_empty())
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    counties.sort();
    let mut zones: Vec<String> = data
        .wells
        .iter()
        .filter_map(|w| w["zone"].as_str().map(|s| s.to_string()))
        .filter(|s| !s.is_empty())
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    zones.sort();
    let filtered: Vec<Value> = data
        .wells
        .iter()
        .filter(|w| county.is_empty() || w["county"].as_str() == Some(county.as_str()))
        .filter(|w| zone.is_empty() || w["zone"].as_str() == Some(zone.as_str()))
        .filter(|w| match status.as_str() {
            "active" => w["active"] == json!(true),
            "disused" => w["active"] == json!(false),
            _ => true,
        })
        .filter(|w| {
            q.is_empty()
                || w["name"].as_str().unwrap_or("").contains(&q)
                || w["well_id"].as_str().unwrap_or("").contains(&q)
                || w["town"].as_str().unwrap_or("").contains(&q)
        })
        .cloned()
        .collect();
    let total = filtered.len();
    let limit = p.limit.unwrap_or(200).clamp(1, 5000);
    let returned: Vec<Value> = filtered.into_iter().take(limit).collect();
    Json(json!({
        "source_zh": "經濟部水利署 地下水水位觀測井井況（data.gov.tw/dataset/32718）+ 年度統計（22224）+ 歷年統計（32717）",
        "source_en": "WRA groundwater observation-well profile (data.gov.tw/dataset/32718) + annual statistics (22224) + historical statistics (32717)",
        "annual_year": data.annual_year,
        "profile_rows": data.profile_rows,
        "annual_rows": data.annual_rows,
        "hist_rows": data.hist_rows,
        "annual_joined_to_profile": data.annual_joined,
        "active_wells": data.wells.iter().filter(|w| w["active"] == json!(true)).count(),
        "counties": counties,
        "zones": zones,
        "total": total,
        "returned": returned.len(),
        "stale": data.stale,
        "wells": returned,
    }))
    .into_response()
}

#[derive(Deserialize)]
struct SummaryQ {
    group: Option<String>,
}

async fn wells_summary(State(app): State<App>, Query(p): Query<SummaryQ>) -> Response {
    let data = match load_wells(&app).await {
        Ok(d) => d,
        Err(e) => return err_json(StatusCode::BAD_GATEWAY, &format!("upstream fetch failed: {e}")),
    };
    let group = p.group.clone().unwrap_or_else(|| "county".to_string());
    let key = if group == "zone" { "zone" } else { "county" };
    let mut groups: BTreeMap<String, Vec<&Value>> = BTreeMap::new();
    for w in &data.wells {
        let name = w[key].as_str().unwrap_or("").to_string();
        if name.is_empty() {
            continue;
        }
        groups.entry(name).or_default().push(w);
    }
    let mut rows: Vec<Value> = groups
        .into_iter()
        .map(|(name, ws)| {
            let anomalies: Vec<f64> = ws
                .iter()
                .filter(|w| w["anomaly_outlier"] != json!(true))
                .filter_map(|w| fnum(&w["anomaly_m"]))
                .collect();
            let mut sorted_anom = anomalies.clone();
            sorted_anom.sort_by(|a, b| a.partial_cmp(b).unwrap());
            json!({
                "name": name,
                "wells": ws.len(),
                "active": ws.iter().filter(|w| w["active"] == json!(true)).count(),
                "with_annual": ws.iter().filter(|w| !w["annual_avg_m"].is_null()).count(),
                "median_annual_avg_m": opt_round(median(ws.iter().filter_map(|w| fnum(&w["annual_avg_m"])).collect()), 3),
                "median_hist_avg_m": opt_round(median(ws.iter().filter_map(|w| fnum(&w["hist_avg_m"])).collect()), 3),
                "median_anomaly_m": opt_round(median(anomalies.clone()), 3),
                "anomaly_q1_m": opt_round(quantile(&sorted_anom, 0.25), 3),
                "anomaly_q3_m": opt_round(quantile(&sorted_anom, 0.75), 3),
                "anomaly_n": anomalies.len(),
                "median_depth_m": opt_round(median(ws.iter().filter_map(|w| fnum(&w["depth_m"])).collect()), 1),
            })
        })
        .collect();
    rows.sort_by(|a, b| {
        b["wells"]
            .as_u64()
            .unwrap_or(0)
            .cmp(&a["wells"].as_u64().unwrap_or(0))
    });
    Json(json!({
        "group": group,
        "annual_year": data.annual_year,
        "note_zh": "距平 = 最新年度（上游年度統計）年平均水位 − 歷年年平均日水位（歷年統計）；中位數彙總，|距平|>5 m 之井視為異常值排除於距平統計並於目錄標示。年度統計上游僅含最新一年，無逐年序列。",
        "note_en": "Anomaly = latest-year annual mean level minus the historical annual-mean daily level; medians are shown and wells with |anomaly| > 5 m are excluded from anomaly statistics and flagged in the catalog. The upstream annual dataset contains only the latest year, not a yearly series.",
        "stale": data.stale,
        "rows": rows,
    }))
    .into_response()
}

// ---------- IoW realtime groundwater ----------

#[derive(Deserialize)]
struct RealtimeQ {
    county: Option<String>,
    q: Option<String>,
    limit: Option<usize>,
}

async fn load_realtime(app: &App) -> Result<(Vec<Value>, bool), String> {
    let (arr, stale) = fetch_json_array(app, URL_IOW, TTL_REALTIME).await?;
    let mut stations = Vec::new();
    for st in &arr {
        let mut value = Value::Null;
        let mut ts = String::new();
        for m in st["Measurements"].as_array().cloned().unwrap_or_default() {
            let t = m["TimeStamp"].as_str().unwrap_or("").to_string();
            if t.starts_with("0001") {
                continue;
            }
            if t >= ts {
                ts = t;
                value = m["Value"].clone();
            }
        }
        stations.push(json!({
            "station_id": st["StationId"],
            "name": st["Name"],
            "county": normalize_county(st["CountyName"].as_str().unwrap_or("")),
            "town": st["TownName"],
            "lat": st["Latitude"],
            "lon": st["Longtiude"],
            "level_m": opt_round(fnum(&value), 3),
            "timestamp": if ts.is_empty() { Value::Null } else { json!(ts.clone()) },
            "fresh_1h": is_fresh(&ts, 3600),
        }));
    }
    stations.sort_by(|a, b| {
        b["timestamp"]
            .as_str()
            .unwrap_or("")
            .cmp(a["timestamp"].as_str().unwrap_or(""))
    });
    Ok((stations, stale))
}

async fn realtime_api(State(app): State<App>, Query(p): Query<RealtimeQ>) -> Response {
    let (stations, stale) = match load_realtime(&app).await {
        Ok(v) => v,
        Err(e) => return err_json(StatusCode::BAD_GATEWAY, &format!("upstream fetch failed: {e}")),
    };
    let county = p.county.clone().unwrap_or_default();
    let q = p.q.clone().unwrap_or_default().trim().to_string();
    let mut counties: Vec<String> = stations
        .iter()
        .filter_map(|s| s["county"].as_str().map(|x| x.to_string()))
        .filter(|s| !s.is_empty())
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    counties.sort();
    // county summary over all stations
    let mut by_county: BTreeMap<String, Vec<&Value>> = BTreeMap::new();
    for s in &stations {
        by_county
            .entry(s["county"].as_str().unwrap_or("").to_string())
            .or_default()
            .push(s);
    }
    let county_rows: Vec<Value> = by_county
        .into_iter()
        .filter(|(name, _)| !name.is_empty())
        .map(|(name, ss)| {
            json!({
                "county": name,
                "stations": ss.len(),
                "fresh_1h": ss.iter().filter(|s| s["fresh_1h"] == json!(true)).count(),
                "median_level_m": opt_round(median(ss.iter().filter_map(|s| fnum(&s["level_m"])).collect()), 3),
            })
        })
        .collect();
    let filtered: Vec<Value> = stations
        .iter()
        .filter(|s| county.is_empty() || s["county"].as_str() == Some(county.as_str()))
        .filter(|s| {
            q.is_empty()
                || s["name"].as_str().unwrap_or("").contains(&q)
                || s["town"].as_str().unwrap_or("").contains(&q)
                || s["station_id"].as_str().unwrap_or("").contains(&q)
        })
        .cloned()
        .collect();
    let total = filtered.len();
    let limit = p.limit.unwrap_or(200).clamp(1, 5000);
    let latest = stations
        .iter()
        .filter_map(|s| s["timestamp"].as_str())
        .max()
        .unwrap_or("")
        .to_string();
    Json(json!({
        "source_zh": "經濟部水利署水資源物聯網 IoW 即時地下水位（iot.wra.gov.tw，免驗證端點）",
        "source_en": "WRA IoW realtime groundwater level (iot.wra.gov.tw, no-auth endpoint)",
        "total_stations": stations.len(),
        "fresh_1h": stations.iter().filter(|s| s["fresh_1h"] == json!(true)).count(),
        "latest_timestamp": if latest.is_empty() { Value::Null } else { json!(latest) },
        "counties": counties,
        "county_summary": county_rows,
        "total": total,
        "returned": total.min(limit),
        "stale": stale,
        "stations": filtered.into_iter().take(limit).collect::<Vec<_>>(),
    }))
    .into_response()
}

// ---------- land subsidence: GNSS trends + contour catalog ----------

fn gnss_county_name(code: &str) -> &'static str {
    match code {
        "10007" => "彰化縣",
        "10009" => "雲林縣",
        "10010" => "嘉義縣",
        "10013" => "屏東縣",
        "66000" => "臺中市",
        "67000" => "臺南市",
        "64000" => "高雄市",
        _ => "",
    }
}

async fn load_gnss(app: &App) -> Result<(Vec<Value>, usize, bool), String> {
    let (rows, stale) = fetch_json_array(app, URL_GNSS, TTL_SLOW).await?;
    let total_rows = rows.len();
    // station -> (name, county_code, monthly sums (year,month)->(sum,count), daily count)
    let mut stations: BTreeMap<String, (String, String, BTreeMap<(i64, i64), (f64, usize)>, usize)> =
        BTreeMap::new();
    for r in &rows {
        let id = sfield(r, "observatoryidentifier");
        let name = sfield(r, "observatoryname");
        let county = sfield(r, "countycode");
        let t = sfield(r, "observationttime");
        let height = match fnum_clean(&r["height"]) {
            Some(h) => h,
            None => continue,
        };
        let year: i64 = match t.get(0..4).and_then(|x| x.parse().ok()) {
            Some(y) => y,
            None => continue,
        };
        let month: i64 = match t.get(5..7).and_then(|x| x.parse().ok()) {
            Some(m) => m,
            None => continue,
        };
        let entry = stations
            .entry(id)
            .or_insert_with(|| (name.clone(), county.clone(), BTreeMap::new(), 0));
        let cell = entry.2.entry((year, month)).or_insert((0.0, 0));
        cell.0 += height;
        cell.1 += 1;
        entry.3 += 1;
    }
    let mut out = Vec::new();
    for (id, (name, county_code, monthly, daily_n)) in stations {
        let points: Vec<(f64, f64, String)> = monthly
            .iter()
            .map(|((y, m), (sum, cnt))| {
                (
                    *y as f64 + (*m as f64 - 0.5) / 12.0,
                    sum / *cnt as f64,
                    format!("{y:04}-{m:02}"),
                )
            })
            .collect();
        let xs: Vec<f64> = points.iter().map(|p| p.0).collect();
        let ys: Vec<f64> = points.iter().map(|p| p.1).collect();
        let trend = trend_json(&xs, &ys);
        // recent 3-year slope (last 36 monthly points)
        let recent = if points.len() >= 24 {
            let tail = &points[points.len().saturating_sub(36)..];
            let rxs: Vec<f64> = tail.iter().map(|p| p.0).collect();
            let rys: Vec<f64> = tail.iter().map(|p| p.1).collect();
            linregress(&rxs, &rys).map(|(s, _, _)| s * 100.0)
        } else {
            None
        };
        let first = points.first();
        let last = points.last();
        // Largest month-to-month step: big jumps suggest equipment/datum
        // changes in the upstream series (verified: several stations jump
        // 15 cm - 5 m in one month), so flag them instead of hiding them.
        let mut max_jump_cm = 0.0f64;
        let mut jump_month = String::new();
        for i in 1..points.len() {
            let j = (points[i].1 - points[i - 1].1).abs() * 100.0;
            if j > max_jump_cm {
                max_jump_cm = j;
                jump_month = points[i].2.clone();
            }
        }
        out.push(json!({
            "station_id": id,
            "name": name,
            "county": gnss_county_name(&county_code),
            "county_code": county_code,
            "daily_obs": daily_n,
            "monthly_points": points.len(),
            "first_month": first.map(|p| p.2.clone()),
            "last_month": last.map(|p| p.2.clone()),
            "first_height_m": opt_round(first.map(|p| p.1), 3),
            "last_height_m": opt_round(last.map(|p| p.1), 3),
            "total_change_cm": opt_round(match (first, last) { (Some(f), Some(l)) => Some((l.1 - f.1) * 100.0), _ => None }, 1),
            "ols_slope_cm_per_year": opt_round(fnum(&trend["ols_slope_per_year"]).map(|v| v * 100.0), 2),
            "sen_slope_cm_per_year": opt_round(fnum(&trend["sen_slope_per_year"]).map(|v| v * 100.0), 2),
            "recent3y_slope_cm_per_year": opt_round(recent, 2),
            "max_monthly_jump_cm": round(max_jump_cm, 1),
            "jump_month": if jump_month.is_empty() { Value::Null } else { json!(jump_month) },
            "jump_suspected": max_jump_cm > 15.0,
            "mk_z": trend["mk_z"],
            "mk_p": trend["mk_p"],
            "verdict": trend["verdict"],
            "monthly": points.iter().map(|p| json!({"month": p.2, "height_m": round(p.1, 4)})).collect::<Vec<_>>(),
        }));
    }
    // Fastest subsiding first by Theil-Sen slope (robust to the level
    // jumps present in some upstream station series).
    out.sort_by(|a, b| {
        let sa = fnum(&a["sen_slope_cm_per_year"]).unwrap_or(0.0);
        let sb = fnum(&b["sen_slope_cm_per_year"]).unwrap_or(0.0);
        sa.partial_cmp(&sb).unwrap()
    });
    Ok((out, total_rows, stale))
}

/// Parse a contour-catalog description like "雲林累積下陷量等值線圖_81至113年"
/// or "2002年區域平均下陷速率等值線" into (region_zh, period_label).
/// ROC years are converted to CE in the period label.
fn parse_contour_desc(desc: &str) -> (String, String) {
    // rate files: "YYYY年區域平均下陷速率等值線"
    let head: String = desc.chars().take(4).collect();
    if head.len() == 4 && head.chars().all(|c| c.is_ascii_digit()) {
        return ("全台區域".to_string(), head);
    }
    let region = desc
        .split("累積下陷")
        .next()
        .unwrap_or("")
        .trim()
        .trim_end_matches("地區")
        .to_string();
    // period after '_' like "81至113年" or "83至103年"
    let mut period = String::new();
    if let Some(idx) = desc.find('_') {
        let tail = &desc[idx + 1..];
        let nums: Vec<i64> = tail
            .split(|c: char| !c.is_ascii_digit())
            .filter(|s| !s.is_empty())
            .filter_map(|s| s.parse().ok())
            .collect();
        if nums.len() >= 2 {
            // ROC year -> CE (values < 200 are ROC)
            let conv = |y: i64| if y < 200 { y + 1911 } else { y };
            period = format!("{}-{}", conv(nums[0]), conv(nums[1]));
        }
    }
    (region, period)
}

fn contour_region_en(region_zh: &str) -> &'static str {
    match region_zh {
        "臺北" | "台北" => "Taipei",
        "桃園" => "Taoyuan",
        "苗栗" => "Miaoli",
        "臺中" | "台中" => "Taichung",
        "彰化" => "Changhua",
        "雲林" => "Yunlin",
        "嘉義" => "Chiayi",
        "臺南" | "台南" => "Tainan",
        "高雄" => "Kaohsiung",
        "舊高雄縣" => "Former Kaohsiung County",
        "屏東" => "Pingtung",
        "宜蘭" => "Yilan",
        "全台" => "Island-wide",
        "全台區域" => "Island-wide (regional)",
        _ => "",
    }
}

async fn load_contours(app: &App) -> Result<(Vec<Value>, bool), String> {
    let (cum_r, rate_r) = tokio::join!(
        fetch_json_array(app, URL_CONTOUR_CUM, TTL_SLOW),
        fetch_json_array(app, URL_CONTOUR_RATE, TTL_SLOW)
    );
    let (cum, s1) = cum_r?;
    let (rate, s2) = rate_r?;
    let mut files = Vec::new();
    for (kind, rows) in [("cumulative", cum), ("rate", rate)] {
        for r in &rows {
            let desc = sfield(r, "檔案描述");
            let (region, period) = parse_contour_desc(&desc);
            let updated = {
                let u = sfield(r, "更新日期");
                if u.is_empty() {
                    sfield(r, "建置日期")
                } else {
                    u
                }
            };
            files.push(json!({
                "kind": kind,
                "description_zh": desc,
                "region_zh": region,
                "region_en": contour_region_en(&region),
                "period": period,
                "format": sfield(r, "檔案格式").to_lowercase(),
                "url": sfield(r, "資源網址"),
                "source_system_zh": sfield(r, "來源系統名稱"),
                "updated": updated,
            }));
        }
    }
    files.sort_by(|a, b| {
        let ka = (
            a["kind"].as_str().unwrap_or("").to_string(),
            a["period"].as_str().unwrap_or("").to_string(),
            a["region_zh"].as_str().unwrap_or("").to_string(),
        );
        let kb = (
            b["kind"].as_str().unwrap_or("").to_string(),
            b["period"].as_str().unwrap_or("").to_string(),
            b["region_zh"].as_str().unwrap_or("").to_string(),
        );
        ka.cmp(&kb)
    });
    Ok((files, s1 || s2))
}

async fn subsidence_api(State(app): State<App>) -> Response {
    let (gnss, gnss_rows, s1) = match load_gnss(&app).await {
        Ok(v) => v,
        Err(e) => return err_json(StatusCode::BAD_GATEWAY, &format!("GNSS upstream fetch failed: {e}")),
    };
    let (contours, s2) = match load_contours(&app).await {
        Ok(v) => v,
        Err(e) => return err_json(StatusCode::BAD_GATEWAY, &format!("contour upstream fetch failed: {e}")),
    };
    // Station coordinates for the map (LASUBSTA); failure degrades to
    // no coordinates instead of failing the whole endpoint.
    let (coords, lasubsta_n, s3) = load_gnss_coords(&app)
        .await
        .unwrap_or_else(|_| (HashMap::new(), 0, true));
    let mut gnss = gnss;
    let mut mapped = 0usize;
    for row in gnss.iter_mut() {
        let code = gnss_station_code(row["station_id"].as_str().unwrap_or("")).to_string();
        let jump = row["jump_suspected"] == json!(true);
        row["map_category"] = json!(classify_subsidence(
            fnum(&row["sen_slope_cm_per_year"]),
            jump
        ));
        if let Some((lat, lon)) = coords.get(&code) {
            row["lat"] = json!(round(*lat, 6));
            row["lon"] = json!(round(*lon, 6));
            mapped += 1;
        } else {
            row["lat"] = Value::Null;
            row["lon"] = Value::Null;
        }
    }
    Json(json!({
        "gnss": {
            "source_zh": "經濟部水利署地層下陷 GNSS 測站監測資訊（data.gov.tw/dataset/36694），每日高程；趨勢為本工具以月平均線性迴歸/Mann-Kendall 估計，非官方下陷速率",
            "source_en": "WRA land-subsidence GNSS station monitoring (data.gov.tw/dataset/36694), daily heights; trends are this tool's monthly-mean OLS/Mann-Kendall estimates, not official subsidence rates",
            "upstream_rows": gnss_rows,
            "stations": gnss.len(),
            "mapped_stations": mapped,
            "lasubsta_stations": lasubsta_n,
            "map_note_zh": "圖台著色依本工具估算之 Sen 斜率（cm/年），非官方下陷速率；跳階疑慮站為無法判讀（灰色），不代表穩定。座標來自水利署 LASUBSTA 圖層以站號對接。",
            "map_note_en": "Map colouring uses this tool's estimated Sen slope (cm/yr), not official subsidence rates; jump-suspected stations are unknown (grey), not stable. Coordinates come from the WRA LASUBSTA layer matched by station code.",
            "rows": gnss,
        },
        "contours": {
            "source_zh": "經濟部水利署地層下陷累積下陷量等值線（data.gov.tw/dataset/58361）與平均下陷速率等值線（58362）：公開者為 KML/SHP 等值線圖檔（水準檢測/InSAR 等大範圍測量成果），非數值表；期間為圖檔涵蓋之測量年份",
            "source_en": "WRA cumulative-subsidence contours (data.gov.tw/dataset/58361) and mean subsidence-rate contours (58362): published as KML/SHP contour map files (levelling/InSAR areal surveys), not numeric tables; periods are the survey years covered",
            "files": contours.len(),
            "rows": contours,
        },
        "stale": s1 || s2 || s3,
    }))
    .into_response()
}

// ---------- v2: GIS map, control areas, application guide, datasets ----------

/// Realtime anomaly category for map colouring. `None` anomaly (no unique
/// name+county match to a profile well with a historical mean), a stale
/// reading (>24 h) or a missing value is "unknown" -- explicitly NOT safe.
fn classify_realtime(anomaly_m: Option<f64>, fresh_24h: bool) -> &'static str {
    match anomaly_m {
        Some(a) if fresh_24h && a < -0.5 => "decline",
        Some(a) if fresh_24h && a < -0.1 => "slight-decline",
        Some(a) if fresh_24h && a <= 0.1 => "near-normal",
        Some(_) if fresh_24h => "rise",
        _ => "unknown",
    }
}

/// Subsidence map category from the tool-estimated Sen slope (cm/yr).
/// Jump-suspected stations are "unknown": their slope is not trustworthy
/// enough to colour as a rate.
fn classify_subsidence(sen_cm_per_year: Option<f64>, jump_suspected: bool) -> &'static str {
    match sen_cm_per_year {
        Some(v) if !jump_suspected && v < -3.0 => "fast",
        Some(v) if !jump_suspected && v < -1.0 => "moderate",
        Some(v) if !jump_suspected && v < 0.0 => "slow",
        Some(_) if !jump_suspected => "stable-or-rising",
        _ => "unknown",
    }
}

async fn map_wells_api(State(app): State<App>) -> Response {
    let (stations, s1) = match load_realtime(&app).await {
        Ok(v) => v,
        Err(e) => return err_json(StatusCode::BAD_GATEWAY, &format!("IoW upstream fetch failed: {e}")),
    };
    let wells = match load_wells(&app).await {
        Ok(d) => d,
        Err(e) => return err_json(StatusCode::BAD_GATEWAY, &format!("well upstream fetch failed: {e}")),
    };
    // Unique (name, county) -> historical mean. Ambiguous names (several
    // layers share a name) are dropped so no wrong pairing is claimed.
    let mut hist: HashMap<(String, String), Option<f64>> = HashMap::new();
    for w in &wells.wells {
        let key = (
            w["name"].as_str().unwrap_or("").trim().to_string(),
            w["county"].as_str().unwrap_or("").to_string(),
        );
        let val = fnum(&w["hist_avg_m"]);
        match hist.get(&key) {
            None => {
                hist.insert(key, val);
            }
            Some(_) => {
                hist.insert(key, None);
            }
        }
    }
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    let mut matched = 0usize;
    let points: Vec<Value> = stations
        .iter()
        .map(|st| {
            let key = (
                st["name"].as_str().unwrap_or("").trim().to_string(),
                st["county"].as_str().unwrap_or("").to_string(),
            );
            let hist_avg = hist.get(&key).copied().flatten();
            let level = fnum(&st["level_m"]);
            let anomaly = match (level, hist_avg) {
                (Some(l), Some(h)) if (l - h).abs() <= 5.0 => Some(l - h),
                _ => None,
            };
            if anomaly.is_some() {
                matched += 1;
            }
            let fresh_24h = is_fresh(st["timestamp"].as_str().unwrap_or(""), 24 * 3600);
            let category = classify_realtime(anomaly, fresh_24h);
            *counts.entry(category).or_insert(0) += 1;
            json!({
                "station_id": st["station_id"], "name": st["name"],
                "county": st["county"], "town": st["town"],
                "lat": st["lat"], "lon": st["lon"],
                "level_m": st["level_m"], "timestamp": st["timestamp"],
                "fresh_1h": st["fresh_1h"], "fresh_24h": fresh_24h,
                "hist_avg_m": opt_round(hist_avg, 3),
                "anomaly_realtime_m": opt_round(anomaly, 3),
                "category": category,
            })
        })
        .collect();
    Json(json!({
        "source_zh": "水利署 IoW 即時地下水位井點 + 觀測井歷年統計（站名+縣市唯一對接）",
        "source_en": "WRA IoW realtime groundwater stations + historical well statistics (unique name+county match)",
        "note_zh": "著色依即時距平 = 即時水位 − 該井歷年年平均日水位（站名+縣市唯一對接且 |距平|≤5 m 才計算）。對接不到、測值逾 24 小時或無值者為「無法判讀」（灰色），不代表安全或水位正常。絕對水位高程跨井不可直接比較。",
        "note_en": "Colouring uses the realtime anomaly = realtime level minus that well's historical annual-mean daily level (only for a unique name+county match with |anomaly| <= 5 m). Unmatched, stale (>24 h) or missing readings are 'unknown' (grey) and do NOT mean safe or normal. Absolute level elevations are not comparable across wells.",
        "total": points.len(), "matched": matched,
        "category_counts": counts,
        "stale": s1 || wells.stale,
        "points": points,
    }))
    .into_response()
}

async fn load_control_areas(app: &App) -> Result<(Vec<Value>, usize, usize, bool), String> {
    let (r1, r2) = tokio::join!(
        fetch_geojson(app, URL_GWCONARE1, TTL_SLOW),
        fetch_geojson(app, URL_GWCONARE2, TTL_SLOW)
    );
    let (g1, s1) = r1?;
    let (g2, s2) = r2?;
    let mut features = Vec::new();
    let mut n1 = 0usize;
    let mut n2 = 0usize;
    for (level, g) in [(1u8, &g1), (2u8, &g2)] {
        for f in g["features"].as_array().cloned().unwrap_or_default() {
            if level == 1 {
                n1 += 1;
            } else {
                n2 += 1;
            }
            let props = &f["properties"];
            let clean = |k: &str| props[k].as_str().unwrap_or("").trim().to_string();
            features.push(json!({
                "type": "Feature",
                "geometry": f["geometry"],
                "properties": {
                    "level": level,
                    "level_zh": if level == 1 { "第一級管制區" } else { "第二級管制區" },
                    "level_en": if level == 1 { "Level-1 control area" } else { "Level-2 control area" },
                    "section_zh": clean("SCNAME"),
                    "section_code": clean("LDCODE"),
                    "section_no": clean("SCNO"),
                    "town_code": clean("TOWN"),
                },
            }));
        }
    }
    Ok((features, n1, n2, s1 || s2))
}

async fn control_areas_api(State(app): State<App>) -> Response {
    let (features, n1, n2, stale) = match load_control_areas(&app).await {
        Ok(v) => v,
        Err(e) => return err_json(StatusCode::BAD_GATEWAY, &format!("GWCONARE upstream fetch failed: {e}")),
    };
    Json(json!({
        "source_zh": "經濟部水利署水利空間資訊服務平台 GWCONARE 地下水管制區（maps.wra.gov.tw ArcGIS MapServer gwconare/gwconare2，免金鑰 GeoJSON，2026-12-25 實測）",
        "source_en": "WRA GIS platform GWCONARE groundwater control areas (maps.wra.gov.tw ArcGIS MapServer gwconare/gwconare2, key-free GeoJSON, verified 2026-12-25)",
        "note_zh": "圖台幾何已簡化（約 55 m）僅供概覽；管制範圍依法以公告之地籍地段為準（111 年 1 月 27 日公告變更），是否位於管制區請以公告附表與受理機關認定為準，不得以本圖判定。屬性僅含地段名/代碼，無縣市欄位。",
        "note_en": "Map geometry is simplified (~55 m) for overview only; the legally binding extent is the announced cadastral sections (announcement revised 2022-01-27). Whether a parcel is inside a control area must be confirmed from the announcement table and the competent authority, not from this map. Attributes carry section name/code only, no county field.",
        "level1_features": n1, "level2_features": n2,
        "wms_url": URL_GIC_WMS,
        "wms_layers_zh": "WMS 圖層 gwconare（第一級）/ gwconare2（第二級），GetCapabilities 2026-12-25 實測 200",
        "official_links": [
            {"name_zh": "水利署地下水管制區公告", "name_en": "WRA groundwater control-area announcement", "url": "https://www.wra.gov.tw/cp.aspx?n=45935"},
            {"name_zh": "水利空間資訊服務平台", "name_en": "WRA GIS information service platform", "url": "https://gic.wra.gov.tw/Gis/"},
            {"name_zh": "地下水管制辦法（全國法規資料庫）", "name_en": "Groundwater Control Regulations (Laws & Regulations Database)", "url": "https://law.moj.gov.tw/LawClass/LawAll.aspx?pcode=J0110026"},
        ],
        "stale": stale,
        "geojson": {"type": "FeatureCollection", "features": features},
    }))
    .into_response()
}

/// LASUBSTA station coordinates keyed by station code (ST_NO), which is the
/// suffix of the GNSS monitoring station id (e.g. A130600LSANES -> ANES).
async fn load_gnss_coords(app: &App) -> Result<(HashMap<String, (f64, f64)>, usize, bool), String> {
    let (g, stale) = fetch_geojson(app, URL_LASUBSTA, TTL_SLOW).await?;
    let feats = g["features"].as_array().cloned().unwrap_or_default();
    let mut map = HashMap::new();
    for f in &feats {
        let code = f["properties"]["ST_NO"].as_str().unwrap_or("").trim().to_string();
        let coords = f["geometry"]["coordinates"].as_array();
        if let (false, Some(c)) = (code.is_empty(), coords) {
            if let (Some(lon), Some(lat)) = (c.first().and_then(|v| v.as_f64()), c.get(1).and_then(|v| v.as_f64())) {
                map.insert(code, (lat, lon));
            }
        }
    }
    Ok((map, feats.len(), stale))
}

fn gnss_station_code(station_id: &str) -> &str {
    station_id.rsplit("LS").next().unwrap_or(station_id)
}

// 22 county/city water-rights receiving authorities. Unit/phone/address
// transcribed from the WRA Water Rights Information Network receiving-
// authority table (verified reachable 2026-12-25); county websites each
// HTTP-checked the same day (Chiayi County site TLS failed standard
// verification and is flagged). Confirm phone numbers before calling.
struct CountyOffice {
    county_zh: &'static str,
    county_en: &'static str,
    authority_zh: &'static str,
    unit_zh: &'static str,
    unit_en: &'static str,
    phone: &'static str,
    address_zh: &'static str,
    website: &'static str,
    note_zh: &'static str,
    note_en: &'static str,
}

const COUNTY_OFFICES: &[CountyOffice] = &[
    CountyOffice { county_zh: "臺北市", county_en: "Taipei City", authority_zh: "臺北市政府", unit_zh: "產業發展局", unit_en: "Department of Economic Development", phone: "02-27208889#1005", address_zh: "臺北市市府路1號", website: "https://www.gov.taipei/", note_zh: "", note_en: "" },
    CountyOffice { county_zh: "新北市", county_en: "New Taipei City", authority_zh: "新北市政府", unit_zh: "水利局水利行政科", unit_en: "Water Resources Department, Water Administration Section", phone: "02-29603456#4972、4948、4957", address_zh: "新北市板橋區中山路一段161號30樓", website: "https://www.ntpc.gov.tw/", note_zh: "", note_en: "" },
    CountyOffice { county_zh: "桃園市", county_en: "Taoyuan City", authority_zh: "桃園市政府", unit_zh: "水務局水利行政科", unit_en: "Department of Water Resources, Water Administration Section", phone: "03-3033688#3700", address_zh: "桃園市桃園區成功路一段32號6樓", website: "https://www.tycg.gov.tw/", note_zh: "", note_en: "" },
    CountyOffice { county_zh: "臺中市", county_en: "Taichung City", authority_zh: "臺中市政府", unit_zh: "水利局水利管理科", unit_en: "Water Resources Bureau, Water Management Section", phone: "04-22289111#53318", address_zh: "台中市豐原區陽明街36號6樓", website: "https://www.taichung.gov.tw/", note_zh: "", note_en: "" },
    CountyOffice { county_zh: "臺南市", county_en: "Tainan City", authority_zh: "臺南市政府水利局", unit_zh: "水利局水利行政科", unit_en: "Water Resources Bureau, Water Administration Section", phone: "06-6331455", address_zh: "台南市新營區民治路36號", website: "https://www.tainan.gov.tw/", note_zh: "", note_en: "" },
    CountyOffice { county_zh: "高雄市", county_en: "Kaohsiung City", authority_zh: "高雄市政府水利局", unit_zh: "水利局水利養護科", unit_en: "Water Resources Bureau, Water Maintenance Section", phone: "07-7995678#2514", address_zh: "高雄市鳳山區光復路二段132號", website: "https://www.kcg.gov.tw/", note_zh: "", note_en: "" },
    CountyOffice { county_zh: "基隆市", county_en: "Keelung City", authority_zh: "基隆市政府", unit_zh: "工務處河川水利科", unit_en: "Public Works Department, River & Water Section", phone: "02-24201122#1917", address_zh: "基隆市義一路1號", website: "https://www.klcg.gov.tw/", note_zh: "", note_en: "" },
    CountyOffice { county_zh: "新竹市", county_en: "Hsinchu City", authority_zh: "新竹市政府", unit_zh: "工務處下水道科", unit_en: "Public Works Department, Sewerage Section", phone: "03-5216121-481", address_zh: "新竹市中正路120號", website: "https://www.hccg.gov.tw/", note_zh: "", note_en: "" },
    CountyOffice { county_zh: "嘉義市", county_en: "Chiayi City", authority_zh: "嘉義市政府", unit_zh: "工務處水利工程科", unit_en: "Public Works Department, Water Engineering Section", phone: "05-2162988", address_zh: "嘉義市中山路199號", website: "https://www.chiayi.gov.tw/", note_zh: "", note_en: "" },
    CountyOffice { county_zh: "新竹縣", county_en: "Hsinchu County", authority_zh: "新竹縣政府", unit_zh: "工務處水利科", unit_en: "Public Works Department, Water Section", phone: "03-5518101-6311", address_zh: "新竹縣竹北市光明六路10號", website: "https://www.hsinchu.gov.tw/", note_zh: "", note_en: "" },
    CountyOffice { county_zh: "苗栗縣", county_en: "Miaoli County", authority_zh: "苗栗縣政府", unit_zh: "水利處土石資源科（一般水）／水利科（溫泉水）", unit_en: "Water Resources Department (general water / hot-spring water sections)", phone: "03-7559629 / 037-559211", address_zh: "苗栗市縣府路100號", website: "https://www.miaoli.gov.tw/", note_zh: "前者為一般水、後者為溫泉水；一般水電話區碼與苗栗不符，為水權資訊網原文，撥打前請先向縣府總機確認。", note_en: "The general-water phone area code does not match Miaoli; transcribed verbatim from the source - confirm via the county switchboard first." },
    CountyOffice { county_zh: "彰化縣", county_en: "Changhua County", authority_zh: "彰化縣政府", unit_zh: "水利資源處水利管理科", unit_en: "Water Resources Department, Water Management Section", phone: "04-7266335", address_zh: "彰化市公園路一段409號", website: "https://www.chcg.gov.tw/", note_zh: "", note_en: "" },
    CountyOffice { county_zh: "南投縣", county_en: "Nantou County", authority_zh: "南投縣政府", unit_zh: "工務處水利工程科", unit_en: "Public Works Department, Water Engineering Section", phone: "049-2222729", address_zh: "南投市中興路660號", website: "https://www.nantou.gov.tw/", note_zh: "", note_en: "" },
    CountyOffice { county_zh: "雲林縣", county_en: "Yunlin County", authority_zh: "雲林縣政府", unit_zh: "水利處水利行政科", unit_en: "Water Resources Department, Water Administration Section", phone: "05-5523546", address_zh: "雲林縣斗六市雲林路二段515號", website: "https://www.yunlin.gov.tw/", note_zh: "", note_en: "" },
    CountyOffice { county_zh: "嘉義縣", county_en: "Chiayi County", authority_zh: "嘉義縣政府", unit_zh: "水利處水利行政科", unit_en: "Water Resources Department, Water Administration Section", phone: "05-3620123-8767", address_zh: "嘉義縣太保市祥和一路東段1號", website: "https://www.cyhg.gov.tw/", note_zh: "縣府官網 TLS 設定較舊，2026-12-25 標準驗證失敗（DH key too small），部分瀏覽器可能無法開啟；申請請以電話/水權資訊網為準。", note_en: "County website TLS is outdated and failed standard verification on 2026-12-25 (DH key too small); some browsers may not open it. Use phone / the Water Rights Information Network." },
    CountyOffice { county_zh: "屏東縣", county_en: "Pingtung County", authority_zh: "屏東縣政府", unit_zh: "水利處水利行政科", unit_en: "Water Resources Department, Water Administration Section", phone: "08-7320415#6846、6854、6848、6844", address_zh: "屏東市自由路527號", website: "https://www.pthg.gov.tw/", note_zh: "", note_en: "" },
    CountyOffice { county_zh: "宜蘭縣", county_en: "Yilan County", authority_zh: "宜蘭縣政府", unit_zh: "水利資源處水利行政科", unit_en: "Water Resources Department, Water Administration Section", phone: "03-9251000#8151、8155、8156、8159、8160、8167", address_zh: "宜蘭市凱旋里3鄰縣政北路1號", website: "https://www.e-land.gov.tw/", note_zh: "", note_en: "" },
    CountyOffice { county_zh: "花蓮縣", county_en: "Hualien County", authority_zh: "花蓮縣政府", unit_zh: "建設處水利科", unit_en: "Construction Department, Water Section", phone: "03-8224127", address_zh: "花蓮市府前路17號", website: "https://www.hl.gov.tw/", note_zh: "", note_en: "" },
    CountyOffice { county_zh: "臺東縣", county_en: "Taitung County", authority_zh: "臺東縣政府", unit_zh: "工務局水利課建設處", unit_en: "Public Works Bureau, Water Section (verbatim from source)", phone: "089-3475550", address_zh: "臺東市中山路276號", website: "https://www.taitung.gov.tw/", note_zh: "承辦單位與電話為水權資訊網原文，格式異常，撥打前請先向縣府總機確認。", note_en: "Unit and phone transcribed verbatim from the source with unusual formatting; confirm via the county switchboard first." },
    CountyOffice { county_zh: "澎湖縣", county_en: "Penghu County", authority_zh: "澎湖縣政府", unit_zh: "工務處下水道科", unit_en: "Public Works Department, Sewerage Section", phone: "06-9264620", address_zh: "澎湖縣馬公市治平路32號", website: "https://www.penghu.gov.tw/", note_zh: "", note_en: "" },
    CountyOffice { county_zh: "金門縣", county_en: "Kinmen County", authority_zh: "金門縣政府", unit_zh: "工務處水利科", unit_en: "Public Works Department, Water Section", phone: "082-312752", address_zh: "金門縣金城鎮民生路60號", website: "https://www.kinmen.gov.tw/", note_zh: "", note_en: "" },
    CountyOffice { county_zh: "連江縣", county_en: "Lienchiang County", authority_zh: "連江縣政府", unit_zh: "環資局資源管理科", unit_en: "Environment & Resources Bureau, Resource Management Section", phone: "083-626520", address_zh: "連江縣南竿鄉復興村214-3號", website: "https://www.matsu.gov.tw/", note_zh: "", note_en: "" },
];

fn counties_json() -> Vec<Value> {
    COUNTY_OFFICES
        .iter()
        .map(|c| json!({
            "county_zh": c.county_zh, "county_en": c.county_en,
            "authority_zh": c.authority_zh,
            "unit_zh": c.unit_zh, "unit_en": c.unit_en,
            "phone": c.phone, "address_zh": c.address_zh,
            "website": c.website,
            "apply_org_url": "https://wr.wra.gov.tw/WRTInfoFrontEnd/Apply/ApplyOrg",
            "note_zh": c.note_zh, "note_en": c.note_en,
        }))
        .collect()
}

async fn apply_api() -> Response {
    Json(json!({
        "title_zh": "地下水申請與核發資訊（非官方整理）",
        "title_en": "Groundwater application & issuance guide (unofficial summary)",
        "disclaimer_zh": "本頁為非官方整理，僅供申請前準備參考；流程、應備文件、規費與期限以水利法、地下水管制辦法、水權登記收費標準、2025-11-11 訂定之水權登記申請作業指引及受理機關最新公告為準。地下水水權由鑿井引水地點所在直轄市、縣（市）政府受理。",
        "disclaimer_en": "Unofficial summary for preparation only. Procedure, documents, fees and deadlines follow the Water Act, Groundwater Control Regulations, water-rights registration fee standard, the 2025-11-11 registration guideline, and the receiving authority's latest announcements. Groundwater rights are received by the city/county government where the well is located.",
        "verified": "2026-12-25",
        "process": [
            {"step": 1, "zh": "確認管制區與用地：先查鑿井地點是否位於地下水第一/二級管制區（以公告地籍地段為準）、土地權屬與用水標的；管制區內新鑿井僅限法規列舉態樣（第一級更嚴格）。", "en": "Check control area and land: whether the well site is in a Level-1/2 groundwater control area (announced cadastral sections govern), land ownership and water-use purpose. New wells in control areas are limited to the statutory cases (stricter for Level 1)."},
            {"step": 2, "zh": "興辦申請：檢具水利建造物建造申請書、工程計畫書圖與說明書、土地所有人同意書或管理機關許可使用證明、水權登記申請書與相關證明文件，向主管機關申請興辦水利事業（鑿井）；審查併行審核水權要件並會（履）勘。", "en": "Development application: submit the hydraulic-structure construction application, engineering plans, landowner consent or land-use permit, water-rights registration application and supporting documents; the authority reviews water-rights requirements in parallel and inspects the site."},
            {"step": 3, "zh": "鑿井施工與竣工：取得建造核准後施工；竣工後辦理抽水試驗、鑿井地層斷面圖等，取得水利建造物合格證明。", "en": "Drilling and completion: drill after construction approval; on completion, run the pumping test, prepare the stratigraphic section, and obtain the structure compliance certificate."},
            {"step": 4, "zh": "水權登記申請：填具地下水水權登記申請書，備齊身分證明、用水範圍資料表（可先上傳水權用水範圍管理系統檢核）、需用水量計算、用水範圍證明文件等，繳納規費後向水源所在地縣市政府提出（書面當面/郵寄或線上登打，依受理機關規定）。", "en": "Water-rights registration: file the groundwater registration application with ID documents, water-use-area table (pre-checkable in the online water-use-area system), water-demand calculations and use-area proof, pay the fees, and submit to the county/city government (in person, by post, or online as the authority provides)."},
            {"step": 5, "zh": "書件審查與補正：受理機關審查書件，不合規定者通知補正（一般 15 日內通知、30 日內補正，展期以一次為限）。", "en": "Document review and correction: the authority reviews the file and requests corrections if needed (generally notified within 15 days, corrected within 30 days, one extension)."},
            {"step": 6, "zh": "履勘：書件審查後排定現場履勘，核對引水地點、水井設施與用水範圍。", "en": "Site inspection: after document review, an on-site inspection verifies the intake location, well facilities and use area."},
            {"step": 7, "zh": "公告與異議：審查通過後公告，利害關係人得於公告期間提出異議，受理機關處理異議後再行核定。", "en": "Public notice and objections: approved cases are publicly announced; interested parties may object during the notice period before final approval."},
            {"step": 8, "zh": "核發水權狀：核定後發給水權狀（或臨時用水執照）；水權有年限（家用/農業/工業/其他多為 3–5 年），屆滿前應申請展限，變更/移轉/消滅亦須登記。", "en": "Issuance: a water-rights certificate (or temporary-use licence) is issued. Rights have a term (mostly 3-5 years for domestic/agricultural/industrial/other use); apply for extension before expiry, and register changes, transfers or extinguishment."},
        ],
        "documents": [
            {"zh": "地下水水權登記申請書（水權資訊網下載 A3/A4，docx/odt/pdf）", "en": "Groundwater water-rights registration application form (A3/A4, docx/odt/pdf from the Water Rights Information Network)"},
            {"zh": "申請人身分證明文件（自然人身分證影本；法人/公司/行號登記證明與代表人身分證影本）", "en": "Applicant ID documents (national ID copy; for companies/organisations, registration proof plus representative ID)"},
            {"zh": "申請登記平面圖（引水地點地段地號、引/輸/排水路線、用水範圍）", "en": "Registration plan map (intake parcel, conveyance/drainage routes, use area)"},
            {"zh": "引水地點地籍資料（受理機關查詢；必要時土地登記/地籍圖謄本）與土地使用同意書或公有土地許可使用證明", "en": "Cadastral data for the intake site (checked by the authority; transcripts if needed) and land-use consent or public-land use permit"},
            {"zh": "用水範圍資料表（依用水標的格式，可先上傳用水範圍管理系統檢核）與用水範圍證明文件", "en": "Water-use-area table for the use purpose (pre-checkable online) and use-area supporting proof"},
            {"zh": "需用水量計算資料；工業/商業另附目的事業主管機關核准文件與用水計畫", "en": "Water-demand calculations; industrial/commercial use also needs sector-authority approval and a water-use plan"},
            {"zh": "興辦階段：鑿井工程計畫書圖與說明書、抽水機馬力簡易計算表", "en": "Development stage: well-drilling engineering plan/drawings and pump-horsepower calculation"},
            {"zh": "取得登記：水井抽水試驗紀錄表、鑿井地層斷面圖、水利建造物合格證明", "en": "Acquisition registration: pumping-test record, stratigraphic section, structure compliance certificate"},
            {"zh": "展限/變更：原水權狀或臨時用水執照正本、歷年逐月引用水量紀錄表、量水設備證明", "en": "Extension/change: original certificate, monthly water-use records, metering-equipment proof"},
        ],
        "fees": {
            "zh": "登記費 NT$1,200 + 狀照費 NT$500 + 履勘費（臺北市/基隆市/新竹市/嘉義市及離島 NT$500；其他直轄市、縣（市）NT$1,000；中央主管機關 NT$1,500）。農業用水得免收；消滅登記免登記費。鑿井查勘費另計（同履勘費額，依各縣市規定）。",
            "en": "Registration NT$1,200 + certificate NT$500 + inspection fee (Taipei/Keelung/Hsinchu City/Chiayi City and offshore islands NT$500; other cities/counties NT$1,000; central authority NT$1,500). Agricultural use may be exempt; extinguishment registration has no registration fee. Well-drilling inspection is charged separately per local rules."
        },
        "timeline": {
            "zh": "水權登記處理期間一般為 52 個工作天（臨時用水 45 個工作天），不含補正、異議、訴訟等期間；以受理機關公告為準。",
            "en": "Registration processing is generally 52 working days (45 for temporary use), excluding correction/objection/litigation periods; the receiving authority's announcement governs."
        },
        "laws": [
            {"name_zh": "水利法", "name_en": "Water Act", "url": "https://law.moj.gov.tw/LawClass/LawAll.aspx?pcode=J0110001"},
            {"name_zh": "地下水管制辦法", "name_en": "Groundwater Control Regulations", "url": "https://law.moj.gov.tw/LawClass/LawAll.aspx?pcode=J0110026"},
            {"name_zh": "水權登記收費標準", "name_en": "Water-Rights Registration Fee Standard", "url": "https://law.moj.gov.tw/LawClass/LawAll.aspx?pcode=J0110025"},
            {"name_zh": "水權登記申請作業指引（2025-11-11 訂定，行政院公報）", "name_en": "Water-Rights Registration Guideline (2025-11-11, Executive Yuan Gazette)", "url": "https://gazette.nat.gov.tw/EG_FileManager/eguploadpub/eg031212/ch04/type2/gov31/num7/Eg.htm"},
        ],
        "official_links": [
            {"name_zh": "經濟部水利署水權資訊網（申請書表、公告查詢）", "name_en": "WRA Water Rights Information Network (forms, announcement search)", "url": "https://wr.wra.gov.tw/", "status": "verified-200-2026-12-25"},
            {"name_zh": "申辦受理機關單位資訊一覽表", "name_en": "Receiving-authority directory", "url": "https://wr.wra.gov.tw/WRTInfoFrontEnd/Apply/ApplyOrg", "status": "verified-200-2026-12-25"},
            {"name_zh": "水權用水範圍管理系統（用水範圍資料表檢核/上傳）", "name_en": "Water-use-area management system (table pre-check/upload)", "url": "https://wr.wra.gov.tw/waterregion", "status": "verified-200-2026-12-25"},
            {"name_zh": "水利署地下水管制區公告", "name_en": "WRA groundwater control-area announcement", "url": "https://www.wra.gov.tw/cp.aspx?n=45935", "status": "verified-200-2026-12-25"},
            {"name_zh": "水利署常見問答：辦理水權登記要向哪個單位申請", "name_en": "WRA FAQ: where to apply for water-rights registration", "url": "https://www.wra.gov.tw/News_Content.aspx?n=4797&s=10201&sms=9071", "status": "verified-200-2026-12-25"},
            {"name_zh": "地下水鑿井業管理資訊系統（各縣市承辦聯絡方式）", "name_en": "Groundwater well-drilling industry system (county contacts)", "url": "https://web.wra.gov.tw/wragwds/GWInfo/contact", "status": "verified-200-2026-12-25"},
            {"name_zh": "水利空間資訊服務平台（管制區圖層查詢）", "name_en": "WRA GIS platform (control-area layers)", "url": "https://gic.wra.gov.tw/Gis/", "status": "verified-200-2026-12-25"},
        ],
        "counties": counties_json(),
        "counties_note_zh": "22 縣市受理單位/電話/地址轉錄自水權資訊網申辦受理機關一覽表（2026-12-25 連結實測 200）；縣市官網逐一 HTTP 驗證（嘉義縣官網 TLS 驗證失敗，已於該列標示）。組織調整或分機異動可能使資料過時，申請前請電話確認；查不到或格式異常者已誠實標示，不假造。",
        "counties_note_en": "Receiving unit/phone/address for the 22 counties/cities transcribed from the Water Rights Information Network directory (link verified 200 on 2026-12-25); each county website was HTTP-checked (Chiayi County TLS failed and is flagged in its row). Reorganisations may outdated entries - confirm by phone before applying. Missing or malformed entries are flagged, never fabricated.",
    }))
    .into_response()
}

fn subsidence_datasets() -> Vec<Value> {
    let topic = "https://opendata.wra.gov.tw/datasets?topic_name=%E5%9C%B0%E5%B1%A4%E4%B8%8B%E9%99%B7&page=1";
    vec![
        json!({"name_zh": "水利署地層下陷 GNSS 測站監測資訊", "name_en": "WRA land-subsidence GNSS station monitoring", "url": "https://data.gov.tw/dataset/36694", "integrated": true, "note_zh": "本工具已串接：38 站每日高程月平均趨勢（工具估算，非官方速率）", "note_en": "Integrated: monthly-mean trends for 38 stations (tool estimate, not official rates)"}),
        json!({"name_zh": "水利空間資訊服務平台提供之水利署地層下陷 GNSS 測站圖", "name_en": "WRA GIS platform GNSS subsidence station map (LASUBSTA)", "url": topic, "integrated": true, "note_zh": "本工具已串接：maps.wra.gov.tw LASUBSTA 圖層 42 站座標，供 GNSS 圖台上圖", "note_en": "Integrated: LASUBSTA layer coordinates for 42 stations, used on the GNSS map"}),
        json!({"name_zh": "水利署地層下陷累積下陷量等值線", "name_en": "WRA cumulative subsidence contours", "url": "https://data.gov.tw/dataset/58361", "integrated": true, "note_zh": "本工具已串接圖檔目錄（KML/SHP 下載連結）", "note_en": "Integrated as a map-file catalog (KML/SHP download links)"}),
        json!({"name_zh": "水利署地層下陷平均下陷速率等值線", "name_en": "WRA mean subsidence-rate contours", "url": "https://data.gov.tw/dataset/58362", "integrated": true, "note_zh": "本工具已串接圖檔目錄（KML/SHP 下載連結）", "note_en": "Integrated as a map-file catalog (KML/SHP download links)"}),
        json!({"name_zh": "水利署地層下陷 GNSS 測站基本資料", "name_en": "WRA GNSS subsidence station basic data", "url": topic, "integrated": false, "note_zh": "目錄連結（水利資料開放平台地層下陷主題）；基本資料未另串接", "note_en": "Catalog link (WRA open-data subsidence topic); basic data not separately integrated"}),
        json!({"name_zh": "水利署地層下陷深層水準樁基本資料", "name_en": "WRA deep-benchmark basic data", "url": "https://data.gov.tw/dataset/58335", "integrated": false, "note_zh": "目錄連結；年度基本資料檔未串接", "note_en": "Catalog link; annual basic-data file not integrated"}),
        json!({"name_zh": "水利署地層下陷深層水準樁監測資訊", "name_en": "WRA deep-benchmark monitoring", "url": "https://data.gov.tw/dataset/58339", "integrated": false, "note_zh": "目錄連結；年度監測資訊檔未串接", "note_en": "Catalog link; annual monitoring file not integrated"}),
        json!({"name_zh": "水利署地層下陷磁環分層監測井基本資料", "name_en": "WRA magnetic-ring compaction-well basic data", "url": "https://data.gov.tw/dataset/41571", "integrated": false, "note_zh": "目錄連結；基本資料未串接", "note_en": "Catalog link; basic data not integrated"}),
        json!({"name_zh": "水利署地層下陷磁環分層監測井監測資訊", "name_en": "WRA magnetic-ring compaction-well monitoring", "url": topic, "integrated": false, "note_zh": "目錄連結（水利資料開放平台地層下陷主題）；監測資訊未串接", "note_en": "Catalog link (WRA open-data subsidence topic); monitoring data not integrated"}),
        json!({"name_zh": "水利空間資訊服務平台提供之水利署磁環分層式地層下陷監測井圖", "name_en": "WRA GIS platform magnetic-ring monitoring-well map", "url": topic, "integrated": false, "note_zh": "目錄連結；圖資未上圖（同平台 subasta 圖層）", "note_en": "Catalog link; layer not mapped (subasta layer on the same platform)"}),
        json!({"name_zh": "水利空間資訊服務平台提供之地層下陷水準高程檢測點", "name_en": "WRA GIS platform subsidence levelling points", "url": topic, "integrated": false, "note_zh": "目錄連結；圖資未上圖（同平台 SWWRB 圖層）", "note_en": "Catalog link; layer not mapped (SWWRB layer on the same platform)"}),
    ]
}

async fn subsidence_datasets_api() -> Response {
    let rows = subsidence_datasets();
    Json(json!({
        "source_zh": "經濟部水利署水利資料開放平台「地層下陷」主題資料集（共 11 筆，2026-12-25 實測）",
        "source_en": "WRA open-data platform 'land subsidence' topic datasets (11 datasets, verified 2026-12-25)",
        "total": rows.len(),
        "integrated": rows.iter().filter(|r| r["integrated"] == json!(true)).count(),
        "note_zh": "已串接者於本工具呈現；未串接者僅提供目錄與官方連結，不假造數值。下陷速率圖台標示為工具估算、非官方速率。",
        "note_en": "Integrated datasets are shown in this tool; the rest are catalog + official links only, with no fabricated values. Map subsidence rates are tool estimates, not official rates.",
        "datasets": rows,
    }))
    .into_response()
}

// ---------- CSV import: user series trend analysis ----------

/// Minimal RFC4180-style CSV parser (quotes, escaped quotes, CRLF, BOM).
fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    field.push('"');
                    chars.next();
                } else {
                    in_quotes = false;
                }
            } else {
                field.push(c);
            }
        } else {
            match c {
                '"' => in_quotes = true,
                ',' => {
                    row.push(field.trim().to_string());
                    field = String::new();
                }
                '\n' => {
                    row.push(field.trim().to_string());
                    field = String::new();
                    if row.iter().any(|f| !f.is_empty()) {
                        rows.push(row);
                    }
                    row = Vec::new();
                }
                '\r' => {}
                _ => field.push(c),
            }
        }
    }
    row.push(field.trim().to_string());
    if row.iter().any(|f| !f.is_empty()) {
        rows.push(row);
    }
    rows
}

const PERSONAL_HINTS: &[&str] = &[
    "姓名", "權利人", "身分證", "身份證", "電話", "手機", "地址", "email", "e-mail",
    "name_of_holder", "holder", "owner", "national_id", "id_number", "phone", "address",
    "聯絡人", "申請人",
];

fn is_personal_column(header: &str) -> bool {
    let h = header.to_lowercase();
    // well/station name columns are not personal data
    if h.contains("well") || h.contains("station") || h.contains("井名") || h.contains("站名") {
        return false;
    }
    PERSONAL_HINTS.iter().any(|hint| h.contains(hint))
}

/// Parse a time cell into decimal year. Accepts CE year (2025), ROC year
/// (114 -> 2025), YYYY-MM, YYYY-MM-DD, YYYY/MM/DD.
fn parse_time_decimal_year(s: &str) -> Option<f64> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    let parts: Vec<&str> = s.split(|c| c == '-' || c == '/').collect();
    let mut year: i64 = parts[0].trim().parse().ok()?;
    if year < 200 {
        year += 1911; // ROC year
    }
    if !(1900..=2100).contains(&year) {
        return None;
    }
    let month: i64 = if parts.len() > 1 {
        parts[1].trim().parse().unwrap_or(1)
    } else {
        1
    };
    let day: i64 = if parts.len() > 2 {
        parts[2].trim().parse().unwrap_or(1)
    } else {
        1
    };
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    Some(year as f64 + ((month - 1) as f64 + (day - 1) as f64 / 31.0) / 12.0)
}

#[derive(Deserialize)]
struct ImportBody {
    csv: String,
}

async fn import_api(Json(body): Json<ImportBody>) -> Response {
    if body.csv.len() > 2_000_000 {
        return err_json(StatusCode::PAYLOAD_TOO_LARGE, "CSV exceeds 2 MB limit");
    }
    let rows = parse_csv(&body.csv);
    if rows.len() < 2 {
        return err_json(StatusCode::BAD_REQUEST, "CSV needs a header row and at least one data row");
    }
    if rows.len() > 50_001 {
        return err_json(StatusCode::PAYLOAD_TOO_LARGE, "CSV exceeds 50,000 row limit");
    }
    let headers: Vec<String> = rows[0].iter().map(|h| h.trim().to_lowercase()).collect();
    let find_col = |names: &[&str]| -> Option<usize> {
        headers.iter().position(|h| names.iter().any(|n| h == n || h.contains(n)))
    };
    let time_col = find_col(&["year", "date", "time", "年份", "年度", "日期", "年月"]);
    let value_col = find_col(&[
        "level", "value", "waterlevel", "height", "水位", "高程", "下陷", "測值",
    ]);
    let group_col = find_col(&[
        "well", "station", "county", "group", "井號", "井名", "站名", "縣市", "分組",
    ]);
    let (time_col, value_col) = match (time_col, value_col) {
        (Some(t), Some(v)) if t != v => (t, v),
        _ => {
            return err_json(
                StatusCode::BAD_REQUEST,
                "CSV must contain a time column (year/date/年份/日期) and a value column (level/value/水位/高程)",
            )
        }
    };
    let dropped: Vec<String> = rows[0]
        .iter()
        .filter(|h| is_personal_column(h))
        .cloned()
        .collect();

    let mut groups: BTreeMap<String, Vec<(f64, f64, String)>> = BTreeMap::new();
    let mut used = 0usize;
    let mut skipped = 0usize;
    for row in &rows[1..] {
        let t_raw = row.get(time_col).cloned().unwrap_or_default();
        let v_raw = row.get(value_col).cloned().unwrap_or_default();
        let (t, v) = match (parse_time_decimal_year(&t_raw), v_raw.trim().parse::<f64>()) {
            (Some(t), Ok(v)) if v.is_finite() => (t, v),
            _ => {
                skipped += 1;
                continue;
            }
        };
        let group = group_col
            .and_then(|c| row.get(c).cloned())
            .filter(|g| !g.trim().is_empty())
            .unwrap_or_else(|| "(all)".to_string());
        groups.entry(group).or_default().push((t, v, t_raw));
        used += 1;
    }
    if used == 0 {
        return err_json(StatusCode::BAD_REQUEST, "no usable data rows (check time/value columns)");
    }
    let group_rows: Vec<Value> = groups
        .into_iter()
        .map(|(name, mut pts)| {
            pts.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
            let xs: Vec<f64> = pts.iter().map(|p| p.0).collect();
            let ys: Vec<f64> = pts.iter().map(|p| p.1).collect();
            let mut trend = trend_json(&xs, &ys);
            trend["group"] = json!(name);
            trend["first_time"] = json!(pts.first().map(|p| p.2.clone()));
            trend["last_time"] = json!(pts.last().map(|p| p.2.clone()));
            trend["points"] = json!(pts
                .iter()
                .map(|p| json!({"t": round(p.0, 4), "label": p.2, "value": p.1}))
                .collect::<Vec<_>>());
            trend
        })
        .collect();
    Json(json!({
        "rows_used": used,
        "rows_skipped": skipped,
        "dropped_personal_columns": dropped,
        "groups": group_rows,
        "note_zh": "趨勢檢定：Mann-Kendall（雙尾、含同值校正）+ Theil-Sen 斜率 + 最小平方迴歸；p<0.05 視為顯著。民國年自動換算西元。個資欄位匯入時即捨棄，不儲存、不回傳其值。序列若有季節性或自相關，p 值僅供參考。",
        "note_en": "Trend tests: Mann-Kendall (two-sided, tie-corrected) + Theil-Sen slope + OLS regression; p<0.05 is significant. ROC years are converted to CE. Personal columns are dropped on import and never stored or returned. With seasonality or autocorrelation, treat p-values as indicative only.",
    }))
    .into_response()
}

// ---------- CSV export ----------

#[derive(Deserialize)]
struct ExportQ {
    dataset: Option<String>,
}

fn csv_escape(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn csv_cell(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        Value::String(s) => csv_escape(s),
        _ => csv_escape(&v.to_string()),
    }
}

async fn export_csv(State(app): State<App>, Query(q): Query<ExportQ>) -> Response {
    let dataset = q.dataset.clone().unwrap_or_else(|| "wells".to_string());
    let mut out = String::from("\u{feff}"); // BOM for Excel zh-TW
    let result: Result<(), String> = async {
        match dataset.as_str() {
            "wells" => {
                let data = load_wells(&app).await?;
                out.push_str(&format!(
                    "# taiwan-groundwater wells export; annual_year={:?}; source: WRA data.gov.tw 32718+22224+32717\n",
                    data.annual_year
                ));
                let cols = [
                    "well_id", "name", "county", "town", "zone", "layer", "depth_m",
                    "well_elevation_m", "ground_height_m", "twd97_x", "twd97_y", "active",
                    "annual_avg_m", "annual_max_daily_m", "annual_min_daily_m", "hist_avg_m",
                    "anomaly_m", "obs_years",
                ];
                out.push_str(&cols.join(","));
                out.push('\n');
                for w in &data.wells {
                    out.push_str(
                        &cols
                            .iter()
                            .map(|c| csv_cell(&w[*c]))
                            .collect::<Vec<_>>()
                            .join(","),
                    );
                    out.push('\n');
                }
            }
            "county-summary" => {
                let data = load_wells(&app).await?;
                out.push_str("# taiwan-groundwater county summary; source: WRA data.gov.tw 32718+22224+32717\n");
                out.push_str("county,wells,active,with_annual,median_annual_avg_m,median_hist_avg_m,median_anomaly_m,anomaly_n,median_depth_m\n");
                let mut groups: BTreeMap<String, Vec<&Value>> = BTreeMap::new();
                for w in &data.wells {
                    let name = w["county"].as_str().unwrap_or("").to_string();
                    if !name.is_empty() {
                        groups.entry(name).or_default().push(w);
                    }
                }
                for (name, ws) in groups {
                    let anomalies: Vec<f64> = ws
                        .iter()
                        .filter(|w| w["anomaly_outlier"] != json!(true))
                        .filter_map(|w| fnum(&w["anomaly_m"]))
                        .collect();
                    let cells = [
                        csv_escape(&name),
                        ws.len().to_string(),
                        ws.iter().filter(|w| w["active"] == json!(true)).count().to_string(),
                        ws.iter().filter(|w| !w["annual_avg_m"].is_null()).count().to_string(),
                        csv_cell(&opt_round(median(ws.iter().filter_map(|w| fnum(&w["annual_avg_m"])).collect()), 3)),
                        csv_cell(&opt_round(median(ws.iter().filter_map(|w| fnum(&w["hist_avg_m"])).collect()), 3)),
                        csv_cell(&opt_round(median(anomalies.clone()), 3)),
                        anomalies.len().to_string(),
                        csv_cell(&opt_round(median(ws.iter().filter_map(|w| fnum(&w["depth_m"])).collect()), 1)),
                    ];
                    out.push_str(&cells.join(","));
                    out.push('\n');
                }
            }
            "realtime" => {
                let (stations, _) = load_realtime(&app).await?;
                out.push_str("# taiwan-groundwater IoW realtime groundwater; source: iot.wra.gov.tw/groundwaterlevel/stations\n");
                out.push_str("station_id,name,county,town,lat,lon,level_m,timestamp,fresh_1h\n");
                for s in &stations {
                    let cols = ["station_id", "name", "county", "town", "lat", "lon", "level_m", "timestamp", "fresh_1h"];
                    out.push_str(&cols.iter().map(|c| csv_cell(&s[*c])).collect::<Vec<_>>().join(","));
                    out.push('\n');
                }
            }
            "gnss" => {
                let (gnss, _, _) = load_gnss(&app).await?;
                out.push_str("# taiwan-groundwater GNSS subsidence trends (tool-estimated from monthly means, not official rates); source: WRA data.gov.tw 36694\n");
                out.push_str("station_id,name,county,daily_obs,monthly_points,first_month,last_month,total_change_cm,ols_slope_cm_per_year,sen_slope_cm_per_year,recent3y_slope_cm_per_year,mk_z,mk_p,verdict\n");
                for s in &gnss {
                    let cols = [
                        "station_id", "name", "county", "daily_obs", "monthly_points",
                        "first_month", "last_month", "total_change_cm", "ols_slope_cm_per_year",
                        "sen_slope_cm_per_year", "recent3y_slope_cm_per_year", "mk_z", "mk_p",
                        "verdict",
                    ];
                    out.push_str(&cols.iter().map(|c| csv_cell(&s[*c])).collect::<Vec<_>>().join(","));
                    out.push('\n');
                }
            }
            "contours" => {
                let (contours, _) = load_contours(&app).await?;
                out.push_str("# taiwan-groundwater subsidence contour file catalog; source: WRA data.gov.tw 58361+58362\n");
                out.push_str("kind,region_zh,region_en,period,format,updated,description_zh,url\n");
                for s in &contours {
                    let cols = ["kind", "region_zh", "region_en", "period", "format", "updated", "description_zh", "url"];
                    out.push_str(&cols.iter().map(|c| csv_cell(&s[*c])).collect::<Vec<_>>().join(","));
                    out.push('\n');
                }
            }
            "counties" => {
                out.push_str("# taiwan-groundwater 22 county/city water-rights receiving authorities; source: WRA Water Rights Information Network directory (verified 2026-12-25), confirm phone before calling\n");
                out.push_str("county_zh,county_en,authority_zh,unit_zh,unit_en,phone,address_zh,website,apply_org_url,note_zh\n");
                for c in counties_json() {
                    let cols = ["county_zh", "county_en", "authority_zh", "unit_zh", "unit_en", "phone", "address_zh", "website", "apply_org_url", "note_zh"];
                    out.push_str(&cols.iter().map(|k| csv_cell(&c[*k])).collect::<Vec<_>>().join(","));
                    out.push('\n');
                }
            }
            "control-areas" => {
                let (features, _, _, _) = load_control_areas(&app).await?;
                out.push_str("# taiwan-groundwater GWCONARE control-area feature summary (geometry simplified on map; legal extent = announced cadastral sections); source: maps.wra.gov.tw gwconare/gwconare2\n");
                out.push_str("level,level_zh,section_zh,section_code,section_no,town_code\n");
                for f in &features {
                    let pr = &f["properties"];
                    let cols = ["level", "level_zh", "section_zh", "section_code", "section_no", "town_code"];
                    out.push_str(&cols.iter().map(|k| csv_cell(&pr[*k])).collect::<Vec<_>>().join(","));
                    out.push('\n');
                }
            }
            "subsidence-datasets" => {
                out.push_str("# taiwan-groundwater WRA land-subsidence open datasets catalog (11); source: opendata.wra.gov.tw subsidence topic (verified 2026-12-25)\n");
                out.push_str("name_zh,name_en,url,integrated,note_zh\n");
                for d in subsidence_datasets() {
                    let cols = ["name_zh", "name_en", "url", "integrated", "note_zh"];
                    out.push_str(&cols.iter().map(|k| csv_cell(&d[*k])).collect::<Vec<_>>().join(","));
                    out.push('\n');
                }
            }
            _ => return Err(format!("unknown dataset: {dataset}")),
        }
        Ok(())
    }
    .await;
    match result {
        Ok(()) => Response::builder()
            .header(header::CONTENT_TYPE, "text/csv; charset=utf-8")
            .header(
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"taiwan-groundwater-{dataset}.csv\""),
            )
            .body(axum::body::Body::from(out))
            .unwrap(),
        Err(e) => err_json(StatusCode::BAD_GATEWAY, &e),
    }
}

// ---------- sources / health ----------

async fn sources(State(app): State<App>) -> Response {
    let probe = |url: &'static str, ttl: u64| {
        let app = app.clone();
        async move {
            match fetch_json_array(&app, url, ttl).await {
                Ok((rows, stale)) => (true, rows.len(), stale, String::new()),
                Err(e) => (false, 0, false, e),
            }
        }
    };
    let (w_ok, w_n, w_stale, w_err) = probe(URL_WELLS, TTL_SLOW).await;
    let (a_ok, a_n, a_stale, a_err) = probe(URL_ANNUAL, TTL_SLOW).await;
    let (h_ok, h_n, h_stale, h_err) = probe(URL_HIST, TTL_SLOW).await;
    let (i_ok, i_n, i_stale, i_err) = probe(URL_IOW, TTL_REALTIME).await;
    let (g_ok, g_n, g_stale, g_err) = probe(URL_GNSS, TTL_SLOW).await;
    let (c_ok, c_n, c_stale, c_err) = probe(URL_CONTOUR_CUM, TTL_SLOW).await;
    let (r_ok, r_n, r_stale, r_err) = probe(URL_CONTOUR_RATE, TTL_SLOW).await;
    let (gw_ok, gw_n, gw_stale, gw_err) = match load_control_areas(&app).await {
        Ok((_, n1, n2, stale)) => (true, n1 + n2, stale, String::new()),
        Err(e) => (false, 0, false, e),
    };
    let (la_ok, la_n, la_stale, la_err) = match load_gnss_coords(&app).await {
        Ok((_, n, stale)) => (true, n, stale, String::new()),
        Err(e) => (false, 0, false, e),
    };

    let mk = |id: &str,
              name_zh: &str,
              name_en: &str,
              data_gov: &str,
              auth: &str,
              api: &str,
              ok: bool,
              n: usize,
              stale: bool,
              err: String,
              note_zh: &str,
              note_en: &str| {
        json!({
            "id": id, "name_zh": name_zh, "name_en": name_en,
            "data_gov_tw": if data_gov.is_empty() { Value::Null } else { json!(data_gov) },
            "auth": auth, "api": api,
            "status": if ok { "ok" } else { "error" },
            "records": n, "stale": stale,
            "error": if err.is_empty() { Value::Null } else { json!(err) },
            "note_zh": note_zh, "note_en": note_en,
        })
    };
    Json(json!({
        "service": "taiwan-groundwater",
        "version": env!("CARGO_PKG_VERSION"),
        "verified": "2026-12-25",
        "sources": [
            mk("well-profile", "地下水水位觀測井井況", "Groundwater observation-well profile",
               "https://data.gov.tw/dataset/32718", "none", "/api/wells",
               w_ok, w_n, w_stale, w_err,
               "實測 1,006 口井（934 口未廢站）；縣市/鄉鎮/地下水區/井深/井頂高/TWD97 座標。個別列縣市與地址不一致，判讀請留意。",
               "1,006 wells verified (934 not decommissioned); county/town/groundwater zone/depth/wellhead elevation/TWD97 coordinates. A few rows have county/address mismatches."),
            mk("annual-stats", "地下水水位年度統計", "Groundwater level annual statistics",
               "https://data.gov.tw/dataset/22224", "none", "/api/wells",
               a_ok, a_n, a_stale, a_err,
               "實測僅最新一年（2025 年 830 井）年平均/最高日/最低日水位，平均海水面基準；上游每年覆寫，無逐年序列。",
               "Latest year only (830 wells in 2025): annual mean / max daily / min daily level vs mean sea level; upstream overwrites yearly, no yearly series."),
            mk("historical-stats", "地下水水位歷年統計", "Groundwater level historical statistics",
               "https://data.gov.tw/dataset/32717", "none", "/api/wells",
               h_ok, h_n, h_stale, h_err,
               "每井一列歷年彙總（歷年年平均日水位、歷年最高/最低、觀測年數），非逐年序列；距平以此為基準。",
               "One historical summary row per well (historical annual-mean daily level, extremes, observation years), not a yearly series; anomaly baseline."),
            mk("iow-realtime", "水利署 IoW 即時地下水位", "WRA IoW realtime groundwater level",
               "", "none", "/api/realtime",
               i_ok, i_n, i_stale, i_err,
               "免驗證端點實測 782 站最新水位；井號無公開對接鍵，圖台僅以站名+縣市唯一對接歷年平均計算即時距平，對接不到標示無法判讀。",
               "No-auth endpoint, 782 stations verified; no public ID join key, so the map joins historical means only on a unique name+county match and marks the rest unknown."),
            mk("gnss-subsidence", "水利署地層下陷 GNSS 測站監測資訊", "WRA land-subsidence GNSS station monitoring",
               "https://data.gov.tw/dataset/36694", "none", "/api/subsidence",
               g_ok, g_n, g_stale, g_err,
               "實測 38 站、2011-2025 每日高程 76,970 筆；趨勢為本工具月平均估計，非官方下陷速率。",
               "38 stations, 76,970 daily heights 2011-2025 verified; trends are this tool's monthly-mean estimates, not official rates."),
            mk("contour-cumulative", "水利署地層下陷累積下陷量等值線", "WRA cumulative subsidence contours",
               "https://data.gov.tw/dataset/58361", "none", "/api/subsidence",
               c_ok, c_n, c_stale, c_err,
               "公開者為 KML/SHP 等值線圖檔目錄（地區×測量期間），非數值表；本工具提供目錄與下載連結。",
               "Published as a KML/SHP contour-map file catalog (region x survey period), not a numeric table; this tool lists files and download links."),
            mk("contour-rate", "水利署地層下陷平均下陷速率等值線", "WRA mean subsidence-rate contours",
               "https://data.gov.tw/dataset/58362", "none", "/api/subsidence",
               r_ok, r_n, r_stale, r_err,
               "2002-2025 年逐年區域平均下陷速率等值線圖檔（KML/SHP）；速率值在圖檔內，非即時沉陷速率。",
               "Yearly regional mean-rate contour files 2002-2025 (KML/SHP); rate values live inside the map files, not realtime rates."),
            mk("gwconare-control-areas", "地下水管制區 GWCONARE（第一/二級）", "Groundwater control areas GWCONARE (Level 1/2)",
               "", "none", "/api/control-areas",
               gw_ok, gw_n, gw_stale, gw_err,
               "maps.wra.gov.tw ArcGIS MapServer gwconare（第一級 1 個 MultiPolygon）/gwconare2（第二級 11 個）免金鑰 GeoJSON 實測可用，WMS GetCapabilities 200；圖台幾何簡化約 55 m，管制範圍以公告地籍地段為準。",
               "Key-free GeoJSON verified on maps.wra.gov.tw ArcGIS MapServer gwconare (Level 1, 1 MultiPolygon) / gwconare2 (Level 2, 11 features); WMS GetCapabilities 200. Map geometry simplified to ~55 m; legal extent is the announced cadastral sections."),
            mk("lasubsta-gnss-coords", "地層下陷 GNSS 測站圖 LASUBSTA（座標）", "GNSS subsidence station map LASUBSTA (coordinates)",
               "", "none", "/api/subsidence",
               la_ok, la_n, la_stale, la_err,
               "同 MapServer 圖層 19 實測 42 站座標，以站號對接 38 站 GNSS 趨勢上圖；下陷速率為工具估算、非官方速率。",
               "Layer 19 of the same MapServer, 42 station coordinates verified, matched by station code to the 38 GNSS trend stations; rates are tool estimates, not official."),
            {
                "id": "water-rights-apply-directory",
                "name_zh": "水權資訊網申辦受理機關一覽表 + 22 縣市官網",
                "name_en": "Water Rights Information Network receiving-authority directory + 22 county websites",
                "data_gov_tw": null, "auth": "none", "api": "/api/apply",
                "status": "ok", "records": 22, "stale": false, "error": null,
                "note_zh": "受理單位/電話/地址轉錄自水權資訊網（2026-12-25 連結實測 200），縣市官網逐一 HTTP 驗證（嘉義縣 TLS 失敗已標示）；申請前請電話確認。",
                "note_en": "Unit/phone/address transcribed from the Water Rights Information Network (verified 200 on 2026-12-25); county websites HTTP-checked individually (Chiayi County TLS failure flagged). Confirm by phone before applying.",
            },
            {
                "id": "subsidence-datasets-catalog",
                "name_zh": "水利署地層下陷開放資料集目錄（11 筆）",
                "name_en": "WRA land-subsidence open-dataset catalog (11 datasets)",
                "data_gov_tw": null, "auth": "none", "api": "/api/subsidence/datasets",
                "status": "ok", "records": 11, "stale": false, "error": null,
                "note_zh": "水利資料開放平台地層下陷主題共 11 筆；已串接 4 筆（GNSS 監測、GNSS 測站圖、累積/速率等值線目錄），其餘目錄+官方連結。",
                "note_en": "11 datasets under the WRA open-data subsidence topic; 4 integrated (GNSS monitoring, GNSS station map, cumulative/rate contour catalogs), the rest catalog + official links.",
            },
            {
                "id": "gsmma-insar",
                "name_zh": "地質調查及礦業管理署 InSAR 地表變形",
                "name_en": "GSMMA InSAR surface deformation",
                "data_gov_tw": null, "auth": "unknown", "api": null,
                "status": "not-integrated", "records": 0, "stale": false, "error": null,
                "note_zh": "未串接：公開以調查報告/PDF 為主，未找到免金鑰機器可讀資料集，不假造。",
                "note_en": "Not integrated: published mainly as reports/PDFs; no key-free machine-readable dataset found. Nothing fabricated.",
            },
            {
                "id": "deep-benchmark-magnetic-ring",
                "name_zh": "深層水準樁/磁環分層監測井",
                "name_en": "Deep benchmarks / magnetic-ring compaction wells",
                "data_gov_tw": "https://data.gov.tw/dataset/58335", "auth": "none", "api": null,
                "status": "not-integrated", "records": 0, "stale": false, "error": null,
                "note_zh": "未串接（本版）：深層水準樁基本資料/監測資訊（58335/58339）與磁環監測井為年度檔案，列入後續擴充。",
                "note_en": "Not integrated in this version: deep-benchmark basic/monitoring data (58335/58339) and magnetic-ring wells are annual files, planned for a later expansion.",
            },
            {
                "id": "modflow-concept",
                "name_zh": "MODFLOW 6 / FloPy（概念參考）",
                "name_en": "MODFLOW 6 / FloPy (concept reference)",
                "data_gov_tw": null, "auth": "none", "api": null,
                "status": "not-integrated", "records": 0, "stale": false, "error": null,
                "note_zh": "USGS MODFLOW 6（CC0）與 FloPy（CC0/BSD）僅參考地下水流/壓密沉陷概念，未內建數值模式；不複製 GPL 程式碼。",
                "note_en": "USGS MODFLOW 6 (CC0) and FloPy (CC0/BSD) referenced for groundwater-flow/compaction concepts only; no numerical model built in, no GPL code copied.",
            },
        ],
    }))
    .into_response()
}

async fn health() -> impl IntoResponse {
    Json(json!({ "status": "ok", "service": "taiwan-groundwater", "version": env!("CARGO_PKG_VERSION") }))
}

// ---------- systemd socket activation + idle auto-exit (house pattern) ----------

static LAST_ACTIVITY: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn idle_now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

async fn track_activity(
    req: axum::extract::Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    LAST_ACTIVITY.store(idle_now_secs(), std::sync::atomic::Ordering::Relaxed);
    next.run(req).await
}

fn spawn_idle_exit() {
    LAST_ACTIVITY.store(idle_now_secs(), std::sync::atomic::Ordering::Relaxed);
    let timeout: u64 = std::env::var("IDLE_TIMEOUT_SECS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(600);
    if timeout == 0 {
        return;
    }
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(timeout.min(5).max(1)));
        let last = LAST_ACTIVITY.load(std::sync::atomic::Ordering::Relaxed);
        if idle_now_secs().saturating_sub(last) >= timeout {
            println!("idle timeout ({timeout}s) reached, exiting");
            std::process::exit(0);
        }
    });
}

async fn make_listener(addr: &str) -> std::io::Result<tokio::net::TcpListener> {
    let listen_fds: i32 = std::env::var("LISTEN_FDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    #[cfg(unix)]
    return if listen_fds >= 1 {
        use std::os::unix::io::FromRawFd;
        // systemd passes the listening socket as fd 3.
        let std_listener = unsafe { std::net::TcpListener::from_raw_fd(3) };
        std_listener.set_nonblocking(true)?;
        tokio::net::TcpListener::from_std(std_listener)
    } else {
        tokio::net::TcpListener::bind(&addr).await
    };
    #[cfg(not(unix))]
    {
        let _ = listen_fds;
        tokio::net::TcpListener::bind(&addr).await
    }
}

#[tokio::main]
async fn main() {
    let app_state = App {
        cache: Arc::new(Mutex::new(HashMap::new())),
    };
    let app = Router::new()
        .route("/", get(|| async { Html(INDEX) }))
        .route("/api/health", get(health))
        .route("/api/sources", get(sources))
        .route("/api/wells", get(wells_api))
        .route("/api/wells/summary", get(wells_summary))
        .route("/api/realtime", get(realtime_api))
        .route("/api/subsidence", get(subsidence_api))
        .route("/api/subsidence/datasets", get(subsidence_datasets_api))
        .route("/api/map/wells", get(map_wells_api))
        .route("/api/control-areas", get(control_areas_api))
        .route("/api/apply", get(apply_api))
        .route("/api/export.csv", get(export_csv))
        .route("/api/import", post(import_api))
        .with_state(app_state)
        .layer(axum::middleware::from_fn(track_activity));
    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(8908);
    let addr = std::env::var("BIND_ADDR").unwrap_or_else(|_| format!("127.0.0.1:{port}"));
    println!("taiwan-groundwater listening on http://{addr}");
    let listener = match make_listener(&addr).await {
        Ok(v) => v,
        Err(e) => { eprintln!("error: cannot bind {addr}: {e} (address already in use or invalid; set PORT or BIND_ADDR to a free address)"); std::process::exit(1); }
    };
    spawn_idle_exit();
    if let Err(e) = axum::serve(listener, app).await { eprintln!("error: server failed: {e}"); std::process::exit(1); }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn median_and_quantile() {
        assert_eq!(median(vec![3.0, 1.0, 2.0]), Some(2.0));
        assert_eq!(median(vec![1.0, 2.0, 3.0, 4.0]), Some(2.5));
        assert_eq!(median(vec![]), None);
        let s = vec![1.0, 2.0, 3.0, 4.0, 5.0];
        assert_eq!(quantile(&s, 0.25), Some(2.0));
        assert_eq!(quantile(&s, 0.5), Some(3.0));
    }

    #[test]
    fn linregress_known() {
        // y = 2x + 1 exactly
        let (slope, intercept, r) =
            linregress(&[0.0, 1.0, 2.0, 3.0], &[1.0, 3.0, 5.0, 7.0]).unwrap();
        assert!((slope - 2.0).abs() < 1e-9);
        assert!((intercept - 1.0).abs() < 1e-9);
        assert!((r - 1.0).abs() < 1e-9);
        // subsiding: -0.05 m/yr
        let (slope, _, _) =
            linregress(&[2020.0, 2021.0, 2022.0, 2023.0], &[10.0, 9.95, 9.90, 9.85]).unwrap();
        assert!((slope + 0.05).abs() < 1e-9);
    }

    #[test]
    fn mann_kendall_increasing() {
        // strictly increasing n=5: S = 10 (all pairs concordant)
        let (s, z, p) = mann_kendall(&[1.0, 2.0, 3.0, 4.0, 5.0]).unwrap();
        assert_eq!(s, 10);
        assert!(z > 0.0);
        assert!(p < 0.05, "p={p}");
    }

    #[test]
    fn mann_kendall_decreasing_and_constant() {
        let (s, z, p) = mann_kendall(&[5.0, 4.0, 3.0, 2.0, 1.0]).unwrap();
        assert_eq!(s, -10);
        assert!(z < 0.0 && p < 0.05);
        // constant series: all ties, S=0, p=1
        let (s, z, p) = mann_kendall(&[2.0, 2.0, 2.0, 2.0]).unwrap();
        assert_eq!(s, 0);
        assert_eq!(z, 0.0);
        assert_eq!(p, 1.0);
        assert!(mann_kendall(&[1.0, 2.0]).is_none());
    }

    #[test]
    fn sen_slope_known() {
        // y = 0.5x: every pairwise slope is 0.5
        let sen = sen_slope(&[0.0, 1.0, 2.0, 4.0], &[0.0, 0.5, 1.0, 2.0]).unwrap();
        assert!((sen - 0.5).abs() < 1e-9);
        // outlier-resistant: median pairwise slope stays near 1
        let sen = sen_slope(&[0.0, 1.0, 2.0, 3.0, 4.0], &[0.0, 1.0, 2.0, 3.0, 100.0]).unwrap();
        assert!((sen - 1.0).abs() < 1e-9);
    }

    #[test]
    fn trend_verdicts() {
        let xs: Vec<f64> = (0..10).map(|i| 2015.0 + i as f64).collect();
        let up: Vec<f64> = (0..10).map(|i| i as f64 * 0.1).collect();
        assert_eq!(trend_json(&xs, &up)["verdict"], json!("increasing"));
        let down: Vec<f64> = (0..10).map(|i| 5.0 - i as f64 * 0.2).collect();
        assert_eq!(trend_json(&xs, &down)["verdict"], json!("decreasing"));
        let flat = vec![3.0; 10];
        assert_eq!(trend_json(&xs, &flat)["verdict"], json!("no-significant-trend"));
    }

    #[test]
    fn parse_contour_descriptions() {
        let (region, period) = parse_contour_desc("雲林累積下陷量等值線圖_81至113年");
        assert_eq!(region, "雲林");
        assert_eq!(period, "1992-2024"); // ROC 81/113 -> CE
        let (region, period) = parse_contour_desc("宜蘭地區累積下陷量等值圖_81至103年");
        assert_eq!(region, "宜蘭");
        assert_eq!(period, "1992-2014");
        let (region, period) = parse_contour_desc("2002年區域平均下陷速率等值線");
        assert_eq!(region, "全台區域");
        assert_eq!(period, "2002");
        let (_, period) = parse_contour_desc("桃園累積下陷量等值線圖");
        assert_eq!(period, "");
        assert_eq!(contour_region_en("雲林"), "Yunlin");
    }

    #[test]
    fn parse_time_and_roc_year() {
        assert_eq!(parse_time_decimal_year("2025"), Some(2025.0));
        assert_eq!(parse_time_decimal_year("114"), Some(2025.0)); // ROC 114
        let v = parse_time_decimal_year("2025-07-01").unwrap();
        assert!((v - 2025.5).abs() < 0.01);
        assert!(parse_time_decimal_year("abc").is_none());
        assert!(parse_time_decimal_year("").is_none());
    }

    #[test]
    fn csv_import_drops_personal() {
        assert!(is_personal_column("holder_name"));
        assert!(is_personal_column("權利人姓名"));
        assert!(is_personal_column("電話"));
        assert!(!is_personal_column("well_name"));
        assert!(!is_personal_column("井名"));
        assert!(!is_personal_column("level_m"));
        let rows = parse_csv("year,level,holder_name\n2024,1.5,\"A, B\"\n");
        assert_eq!(rows[1][2], "A, B");
    }

    #[test]
    fn realtime_and_subsidence_categories() {
        assert_eq!(classify_realtime(Some(-1.2), true), "decline");
        assert_eq!(classify_realtime(Some(-0.3), true), "slight-decline");
        assert_eq!(classify_realtime(Some(0.0), true), "near-normal");
        assert_eq!(classify_realtime(Some(0.4), true), "rise");
        // unknown must never read as safe/normal
        assert_eq!(classify_realtime(None, true), "unknown");
        assert_eq!(classify_realtime(Some(0.0), false), "unknown");
        assert_eq!(classify_subsidence(Some(-4.0), false), "fast");
        assert_eq!(classify_subsidence(Some(-2.0), false), "moderate");
        assert_eq!(classify_subsidence(Some(-0.5), false), "slow");
        assert_eq!(classify_subsidence(Some(0.2), false), "stable-or-rising");
        assert_eq!(classify_subsidence(Some(-4.0), true), "unknown");
        assert_eq!(classify_subsidence(None, false), "unknown");
        assert_eq!(gnss_station_code("A130600LSANES"), "ANES");
    }

    #[test]
    fn county_directory_and_datasets_complete() {
        assert_eq!(COUNTY_OFFICES.len(), 22);
        let mut names: Vec<&str> = COUNTY_OFFICES.iter().map(|c| c.county_zh).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), 22);
        for c in COUNTY_OFFICES {
            assert!(!c.phone.is_empty() && !c.unit_zh.is_empty());
            assert!(c.website.starts_with("https://"));
            assert!(!c.county_en.is_empty() && !c.unit_en.is_empty());
        }
        let ds = subsidence_datasets();
        assert_eq!(ds.len(), 11);
        assert_eq!(ds.iter().filter(|d| d["integrated"] == json!(true)).count(), 4);
        assert_eq!(counties_json().len(), 22);
    }

    #[test]
    fn county_normalize_and_sentinels() {
        assert_eq!(normalize_county("臺灣省雲林縣"), "雲林縣");
        assert_eq!(normalize_county("福建省金門縣"), "金門縣");
        assert_eq!(normalize_county("臺北市"), "臺北市");
        assert_eq!(fnum_clean(&json!("-99.99")), None);
        assert_eq!(fnum_clean(&json!("3.25")), Some(3.25));
        assert_eq!(gnss_county_name("10009"), "雲林縣");
    }
}
