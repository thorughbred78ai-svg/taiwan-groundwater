#!/usr/bin/env python3
"""taiwan-groundwater API example (Python standard library only).

Start the service first:  cargo run --release   (http://127.0.0.1:8908)
"""
import json
import urllib.request

BASE = "http://127.0.0.1:8908"


def get(path):
    with urllib.request.urlopen(BASE + path, timeout=120) as r:
        return json.load(r)


def main():
    print(get("/api/health"))

    wells = get("/api/wells?county=%E9%9B%B2%E6%9E%97%E7%B8%A3&limit=3")  # Yunlin
    print("annual year:", wells["annual_year"], "Yunlin wells:", wells["total"])
    for w in wells["wells"]:
        print(w["well_id"], w["name"], "annual mean:", w["annual_avg_m"],
              "anomaly:", w["anomaly_m"])

    summary = get("/api/wells/summary?group=county")
    for row in summary["rows"][:3]:
        print(row["name"], "median anomaly (m):", row["median_anomaly_m"])

    realtime = get("/api/realtime?limit=3")
    print("IoW stations:", realtime["total_stations"],
          "fresh:", realtime["fresh_1h"], "latest:", realtime["latest_timestamp"])

    subsidence = get("/api/subsidence")
    fastest = subsidence["gnss"]["rows"][0]
    print("fastest GNSS trend (tool estimate):", fastest["name"],
          fastest["ols_slope_cm_per_year"], "cm/yr")
    print("contour files:", subsidence["contours"]["files"],
          "GNSS mapped:", subsidence["gnss"]["mapped_stations"])

    map_wells = get("/api/map/wells")
    print("map wells:", map_wells["total"], "matched:", map_wells["matched"],
          map_wells["category_counts"])  # unknown != safe

    control = get("/api/control-areas")
    print("control areas L1/L2:", control["level1_features"],
          control["level2_features"])  # legal extent = announced sections

    apply_info = get("/api/apply")
    print("apply counties:", len(apply_info["counties"]),
          "process steps:", len(apply_info["process"]))

    datasets = get("/api/subsidence/datasets")
    print("subsidence datasets:", datasets["total"],
          "integrated:", datasets["integrated"])

    # Trend test on a user series (Mann-Kendall + Theil-Sen + OLS)
    csv = "year,well,level_m\n" + "\n".join(
        f"{2015 + i},ExampleWell,{12.4 - 0.15 * i:.2f}" for i in range(11)
    )
    req = urllib.request.Request(
        BASE + "/api/import",
        data=json.dumps({"csv": csv}).encode(),
        headers={"content-type": "application/json"},
    )
    with urllib.request.urlopen(req, timeout=30) as r:
        result = json.load(r)
    g = result["groups"][0]
    print("trend verdict:", g["verdict"], "Sen slope/yr:", g["sen_slope_per_year"],
          "MK p:", g["mk_p"])


if __name__ == "__main__":
    main()
