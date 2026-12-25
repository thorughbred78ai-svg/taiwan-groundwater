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
            "taiwan-groundwater/1.0 (+https://github.com/thorughbred78ai-svg/taiwan-groundwater)",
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
    Json(json!({
        "gnss": {
            "source_zh": "經濟部水利署地層下陷 GNSS 測站監測資訊（data.gov.tw/dataset/36694），每日高程；趨勢為本工具以月平均線性迴歸/Mann-Kendall 估計，非官方下陷速率",
            "source_en": "WRA land-subsidence GNSS station monitoring (data.gov.tw/dataset/36694), daily heights; trends are this tool's monthly-mean OLS/Mann-Kendall estimates, not official subsidence rates",
            "upstream_rows": gnss_rows,
            "stations": gnss.len(),
            "rows": gnss,
        },
        "contours": {
            "source_zh": "經濟部水利署地層下陷累積下陷量等值線（data.gov.tw/dataset/58361）與平均下陷速率等值線（58362）：公開者為 KML/SHP 等值線圖檔（水準檢測/InSAR 等大範圍測量成果），非數值表；期間為圖檔涵蓋之測量年份",
            "source_en": "WRA cumulative-subsidence contours (data.gov.tw/dataset/58361) and mean subsidence-rate contours (58362): published as KML/SHP contour map files (levelling/InSAR areal surveys), not numeric tables; periods are the survey years covered",
            "files": contours.len(),
            "rows": contours,
        },
        "stale": s1 || s2,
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
               "免驗證端點實測 782 站最新水位；與井況井號無公開對接鍵，不做逐井配對宣稱。",
               "No-auth endpoint, 782 stations verified; no public join key to the well-profile IDs, so no per-well pairing is claimed."),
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
    if listen_fds >= 1 {
        use std::os::unix::io::FromRawFd;
        // systemd passes the listening socket as fd 3.
        let std_listener = unsafe { std::net::TcpListener::from_raw_fd(3) };
        std_listener.set_nonblocking(true)?;
        tokio::net::TcpListener::from_std(std_listener)
    } else {
        tokio::net::TcpListener::bind(addr).await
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
        .route("/api/export.csv", get(export_csv))
        .route("/api/import", post(import_api))
        .with_state(app_state)
        .layer(axum::middleware::from_fn(track_activity));
    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(8908);
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    println!("taiwan-groundwater listening on http://{addr}");
    let listener = make_listener(&addr.to_string()).await.expect("bind 8908");
    spawn_idle_exit();
    axum::serve(listener, app).await.expect("serve");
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
    fn county_normalize_and_sentinels() {
        assert_eq!(normalize_county("臺灣省雲林縣"), "雲林縣");
        assert_eq!(normalize_county("福建省金門縣"), "金門縣");
        assert_eq!(normalize_county("臺北市"), "臺北市");
        assert_eq!(fnum_clean(&json!("-99.99")), None);
        assert_eq!(fnum_clean(&json!("3.25")), Some(3.25));
        assert_eq!(gnss_county_name("10009"), "雲林縣");
    }
}
