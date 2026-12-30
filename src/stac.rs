// STAC catalog for groundwater / land-subsidence datasets.

use axum::{extract::Path, http::StatusCode, response::{IntoResponse, Json, Response}};
use serde_json::{json, Value};

// STAC 1.0.0 catalog (core + collections only; no item-search claim).
// Spatial extent is the approximate Taiwan catalog extent, not a
// dataset-precision boundary. Temporal extent is unknown upstream,
// so interval is [null, null] and items carry datetime=null with
// cannot_judge -- never a fabricated timestamp, never "safe".
const TW_BBOX: [f64; 4] = [119.3, 21.8, 122.1, 25.4];

fn collection(id: &str, title_zh: &str, title_en: &str, desc_zh: &str, desc_en: &str, asset_href: &str, asset_type: &str) -> Value {
    json!({
        "type": "Collection", "stac_version": "1.0.0", "id": id,
        "title": title_en, "description": desc_en,
        "title_zh": title_zh, "description_zh": desc_zh,
        "license": "various",
        "extent": {"spatial": {"bbox": [TW_BBOX]}, "temporal": {"interval": [[null, null]]}},
        "providers": [{"name": "HHHuang", "roles": ["host"]}],
        "links": [
            {"rel": "self", "href": format!("/stac/collections/{id}"), "type": "application/json"},
            {"rel": "root", "href": "/stac", "type": "application/json"},
            {"rel": "items", "href": format!("/stac/collections/{id}/items"), "type": "application/geo+json"}
        ],
        "assets": {"data": {"href": asset_href, "type": asset_type, "roles": ["data"]}},
        "cannot_judge": ["temporal_extent", "upstream_license_terms"]
    })
}

fn catalog(id: &str, title_zh: &str, title_en: &str, cols: &[Value]) -> Value {
    let mut links = vec![
        json!({"rel": "self", "href": "/stac", "type": "application/json"}),
        json!({"rel": "root", "href": "/stac", "type": "application/json"}),
        json!({"rel": "data", "href": "/stac/collections", "type": "application/json"}),
    ];
    for c in cols {
        links.push(json!({"rel": "child", "href": format!("/stac/collections/{}", c["id"].as_str().unwrap_or("")), "type": "application/json", "title": c["title"]}));
    }
    json!({
        "type": "Catalog", "stac_version": "1.0.0", "id": id,
        "title": title_en, "title_zh": title_zh,
        "description": "STAC catalog of the datasets this service already exposes; cannot_judge fields are unknown upstream, never fabricated and never mean safe.",
        "description_zh": "本服務既有資料集之 STAC 目錄；cannot_judge 為上游未知欄位，不假造、不代表安全。",
        "conformsTo": [
            "https://api.stacspec.org/v1.0.0/core",
            "https://api.stacspec.org/v1.0.0/collections"
        ],
        "links": links
    })
}

fn items(c: &Value) -> Value {
    json!({
        "type": "FeatureCollection", "stac_version": "1.0.0",
        "features": [{
            "type": "Feature", "stac_version": "1.0.0",
            "id": format!("{}-catalog-item", c["id"].as_str().unwrap_or("")),
            "geometry": null, "bbox": TW_BBOX,
            "properties": {"datetime": null, "title": c["title"], "title_zh": c["title_zh"],
                "cannot_judge": ["geometry", "datetime"]},
            "assets": c["assets"],
            "links": [
                {"rel": "collection", "href": format!("/stac/collections/{}", c["id"].as_str().unwrap_or("")), "type": "application/json"},
                {"rel": "root", "href": "/stac", "type": "application/json"}
            ]
        }],
        "links": [{"rel": "self", "href": format!("/stac/collections/{}/items", c["id"].as_str().unwrap_or("")), "type": "application/geo+json"}]
    })
}

fn not_found(id: &str) -> Response {
    (StatusCode::NOT_FOUND, Json(json!({"status": "cannot_judge", "error": "unknown_collection", "id": id,
        "note_zh": "查無此 STAC collection，不假造", "note_en": "Unknown STAC collection; nothing fabricated"}))).into_response()
}

pub fn collections() -> Vec<Value> {
    vec![
        collection("wells", "地下水水位觀測井井況", "Groundwater observation well registry",
            "井況、座標與廢站日（data.gov.tw 32718）", "Well registry with coordinates (data.gov.tw 32718)",
            crate::URL_WELLS, "application/json"),
        collection("annual_levels", "地下水水位年度統計", "Annual groundwater level statistics",
            "僅最新一年，無逐年序列", "Latest year only; no year-by-year series",
            crate::URL_ANNUAL, "application/json"),
        collection("historical_levels", "地下水水位歷年統計", "Historical groundwater level summary",
            "每井歷年彙總，非逐年序列", "Per-well historical summary, not a yearly series",
            crate::URL_HIST, "application/json"),
        collection("iow_realtime", "水利署 IoW 即時地下水位", "WRA IoW realtime groundwater levels",
            "最新測值；過期或無值為無法判讀，不代表安全", "Latest readings; stale/missing is cannot-judge, never safe",
            crate::URL_IOW, "application/json"),
        collection("gnss_subsidence", "地層下陷 GNSS 測站監測", "Land-subsidence GNSS monitoring",
            "每日高程；趨勢為本工具估計、非官方下陷速率", "Daily heights; trends are this tool's estimate, not official subsidence rates",
            crate::URL_GNSS, "application/json"),
        collection("subsidence_contours_cumulative", "累積下陷量等值線目錄", "Cumulative subsidence contour catalog",
            "KML/SHP 圖檔目錄，非數值表", "KML/SHP file catalog, not a numeric table",
            crate::URL_CONTOUR_CUM, "application/json"),
        collection("subsidence_contours_rate", "平均下陷速率等值線目錄", "Subsidence-rate contour catalog",
            "KML/SHP 圖檔目錄，非即時速率", "KML/SHP file catalog, not realtime rates",
            crate::URL_CONTOUR_RATE, "application/json"),
        collection("control_areas_level1", "地下水管制區（第一級）", "Groundwater control areas (level 1)",
            "ArcGIS GeoJSON，幾何簡化僅供概覽，範圍以公告地籍為準", "ArcGIS GeoJSON, simplified geometry for overview only; gazetted parcels prevail",
            crate::URL_GWCONARE1, "application/geo+json"),
        collection("control_areas_level2", "地下水管制區（第二級）", "Groundwater control areas (level 2)",
            "ArcGIS GeoJSON，幾何簡化僅供概覽，範圍以公告地籍為準", "ArcGIS GeoJSON, simplified geometry for overview only; gazetted parcels prevail",
            crate::URL_GWCONARE2, "application/geo+json"),
    ]
}

pub async fn stac_root() -> Json<Value> {
    Json(catalog("taiwan-groundwater", "台灣地下水 STAC 目錄", "Taiwan Groundwater STAC Catalog", &collections()))
}
pub async fn stac_collections() -> Json<Value> {
    Json(json!({"collections": collections(), "links": [{"rel": "self", "href": "/stac/collections", "type": "application/json"}]}))
}
pub async fn stac_collection(Path(id): Path<String>) -> Response {
    match collections().into_iter().find(|c| c["id"] == id) {
        Some(c) => Json(c).into_response(),
        None => not_found(&id),
    }
}
pub async fn stac_items(Path(id): Path<String>) -> Response {
    match collections().into_iter().find(|c| c["id"] == id) {
        Some(c) => Json(items(&c)).into_response(),
        None => not_found(&id),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stac_catalog_shape_and_cannot_judge() {
        let cols = collections();
        assert_eq!(cols.len(), 9);
        let cat = catalog("x", "題", "Title", &cols);
        assert_eq!(cat["type"], "Catalog");
        assert_eq!(cat["stac_version"], "1.0.0");
        for c in &cols {
            assert_eq!(c["type"], "Collection");
            assert!(c["extent"]["temporal"]["interval"][0][0].is_null());
            assert!(c["cannot_judge"].as_array().unwrap().iter().any(|x| x == "temporal_extent"));
            assert!(c["assets"]["data"]["href"].as_str().unwrap().starts_with("https://"));
            let it = items(c);
            assert!(it["features"][0]["properties"]["datetime"].is_null());
        }
        assert!(cols.iter().any(|c| c["id"] == "iow_realtime"));
    }
}
