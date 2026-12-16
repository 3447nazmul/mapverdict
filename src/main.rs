// mapverdict — tiny GIS engine, pure Rust, zero crates.
// CSV (name,lat,lon,value) -> SVG map + JSON spatial report.
// Usage: mapverdict <data.csv> [out.svg] [--buffer KM] [--cluster KM]
//        mapverdict --distance lat1,lon1 lat2,lon2
use std::env;
use std::fs;
use std::process::exit;

#[derive(Clone)]
struct Pt { name: String, lat: f64, lon: f64, value: Option<f64> }

fn haversine(a: (f64, f64), b: (f64, f64)) -> f64 {
    let r = 6371.0;
    let dlat = (b.0 - a.0).to_radians();
    let dlon = (b.1 - a.1).to_radians();
    let s = (dlat / 2.0).sin().powi(2)
        + a.0.to_radians().cos() * b.0.to_radians().cos() * (dlon / 2.0).sin().powi(2);
    2.0 * r * s.sqrt().asin()
}
fn esc(s: &str) -> String { s.replace('&', "&amp;").replace('<', "&lt;") }
fn jesc(s: &str) -> String { s.replace('\\', "\\\\").replace('"', "\\\"") }

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.first().map(|s| s.as_str()) == Some("--distance") {
        let p: Vec<f64> = args[1].split(',').filter_map(|x| x.parse().ok()).collect();
        let q: Vec<f64> = args[2].split(',').filter_map(|x| x.parse().ok()).collect();
        println!("{{\"distanceKm\":{:.2}}}", haversine((p[0], p[1]), (q[0], q[1])));
        return;
    }
    let opt = |name: &str| -> Option<f64> {
        args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).and_then(|v| v.parse().ok())
    };
    let buffer_km = opt("--buffer");
    let cluster_km = opt("--cluster");
    let pos: Vec<&String> = args.iter().filter(|a| !a.starts_with("--"))
        .filter(|a| Some(a.parse::<f64>().unwrap_or(f64::NAN)) != buffer_km && Some(a.parse::<f64>().unwrap_or(f64::NAN)) != cluster_km)
        .collect();
    if pos.is_empty() { eprintln!("usage: mapverdict <data.csv> [out.svg] [--buffer KM] [--cluster KM]"); exit(2); }
    let raw = fs::read_to_string(pos[0]).unwrap_or_else(|e| { eprintln!("{}", e); exit(2); });
    let mut lines = raw.lines();
    let head: Vec<String> = lines.next().unwrap_or("").split(',').map(|s| s.trim().to_lowercase()).collect();
    let idx = |n: &str| head.iter().position(|h| h == n);
    let (li, lo, ni, vi) = (idx("lat"), idx("lon"), idx("name"), idx("value"));
    if li.is_none() || lo.is_none() { eprintln!("CSV needs lat,lon columns"); exit(2); }
    let mut pts: Vec<Pt> = Vec::new();
    let mut findings: Vec<String> = Vec::new();
    for (i, line) in lines.enumerate() {
        if line.trim().is_empty() { continue; }
        let c: Vec<&str> = line.split(',').collect();
        let lat: Option<f64> = c.get(li.unwrap()).and_then(|x| x.trim().parse().ok());
        let lon: Option<f64> = c.get(lo.unwrap()).and_then(|x| x.trim().parse().ok());
        match (lat, lon) {
            (Some(lat), Some(lon)) => {
                let name = ni.and_then(|n| c.get(n)).map(|s| s.trim().to_string())
                    .unwrap_or_else(|| format!("P{}", i + 1));
                if lat.abs() > 90.0 || lon.abs() > 180.0 {
                    findings.push(format!("{{\"level\":\"fail\",\"rule\":\"coordinate-out-of-range\",\"message\":\"{} lat/lon out of range (swapped?)\"}}", jesc(&name)));
                }
                pts.push(Pt { name, lat, lon, value: vi.and_then(|v| c.get(v)).and_then(|x| x.trim().parse().ok()) });
            }
            _ => findings.push(format!("{{\"level\":\"fail\",\"rule\":\"bad-coordinate\",\"message\":\"Row {} non-numeric lat/lon\"}}", i + 2)),
        }
    }
    if pts.is_empty() { println!("{{\"verdict\":\"fail\",\"findings\":[{}]}}", findings.join(",")); exit(1); }
    let min_lat = pts.iter().map(|p| p.lat).fold(f64::MAX, f64::min);
    let max_lat = pts.iter().map(|p| p.lat).fold(f64::MIN, f64::max);
    let min_lon = pts.iter().map(|p| p.lon).fold(f64::MAX, f64::min);
    let max_lon = pts.iter().map(|p| p.lon).fold(f64::MIN, f64::max);
    // clusters single-linkage
    let clusters_json = if let Some(ck) = cluster_km {
        let n = pts.len();
        let mut parent: Vec<usize> = (0..n).collect();
        fn find(p: &mut Vec<usize>, mut i: usize) -> usize { while p[i] != i { let n = p[p[i]]; p[i] = n; i = n; } i }
        for i in 0..n { for j in 0..n {
            if haversine((pts[i].lat, pts[i].lon), (pts[j].lat, pts[j].lon)) <= ck {
                let (a, b) = (find(&mut parent, i), find(&mut parent, j)); parent[a] = b;
            }
        } }
        let mut groups: Vec<Vec<String>> = Vec::new();
        let mut roots: Vec<usize> = Vec::new();
        for i in 0..n { let r = find(&mut parent, i);
            if let Some(k) = roots.iter().position(|x| *x == r) { groups[k].push(pts[i].name.clone()); }
            else { roots.push(r); groups.push(vec![pts[i].name.clone()]); } }
        format!("[{}]", groups.iter().map(|g| format!("[{}]", g.iter().map(|n| format!("\"{}\"", jesc(n))).collect::<Vec<_>>().join(","))).collect::<Vec<_>>().join(","))
    } else { "null".to_string() };
    // nearest
    let nearest_json = pts.iter().enumerate().map(|(i, p)| {
        let mut best: Option<(String, f64)> = None;
        for (j, q) in pts.iter().enumerate() { if i != j {
            let d = haversine((p.lat, p.lon), (q.lat, q.lon));
            if best.as_ref().map(|b| d < b.1).unwrap_or(true) { best = Some((q.name.clone(), d)); }
        } }
        match best { Some((n, d)) => format!("{{\"name\":\"{}\",\"nearest\":{{\"to\":\"{}\",\"km\":{:.2}}}}}", jesc(&p.name), jesc(&n), d),
                     None => format!("{{\"name\":\"{}\",\"nearest\":null}}", jesc(&p.name)) }
    }).collect::<Vec<_>>().join(",");
    // SVG
    let (w, h, pad) = (900.0, 640.0, 70.0);
    let dlat = ((max_lat - min_lat).max(0.01)) * 0.08;
    let dlon = ((max_lon - min_lon).max(0.01)) * 0.08;
    let sx = |lon: f64| pad + (lon - (min_lon - dlon)) / (max_lon - min_lon + 2.0 * dlon) * (w - pad * 2.0);
    let sy = |lat: f64| h - pad - (lat - (min_lat - dlat)) / (max_lat - min_lat + 2.0 * dlat) * (h - pad * 2.0);
    let vals: Vec<f64> = pts.iter().filter_map(|p| p.value).collect();
    let (vmin, vmax) = (vals.iter().cloned().fold(f64::MAX, f64::min), vals.iter().cloned().fold(f64::MIN, f64::max));
    let mut svg = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\" viewBox=\"0 0 {} {}\" font-family=\"sans-serif\"><rect width=\"{}\" height=\"{}\" fill=\"#f0f9ff\"/>", w, h, w, h, w, h);
    for i in 0..=4 {
        let lon = min_lon + (max_lon - min_lon) * i as f64 / 4.0;
        let lat = min_lat + (max_lat - min_lat) * i as f64 / 4.0;
        svg += &format!("<line x1=\"{:.1}\" y1=\"{}\" x2=\"{:.1}\" y2=\"{}\" stroke=\"#bae6fd\"/><text x=\"{:.1}\" y=\"{}\" font-size=\"11\" text-anchor=\"middle\" fill=\"#0369a1\">{:.3}°E</text>", sx(lon), pad, sx(lon), h - pad, sx(lon), h - pad + 18.0, lon);
        svg += &format!("<line x1=\"{}\" y1=\"{:.1}\" x2=\"{}\" y2=\"{:.1}\" stroke=\"#bae6fd\"/><text x=\"{}\" y=\"{:.1}\" font-size=\"11\" text-anchor=\"end\" fill=\"#0369a1\">{:.3}°N</text>", pad, sy(lat), w - pad, sy(lat), pad - 6.0, sy(lat) + 4.0, lat);
    }
    for p in &pts {
        if let Some(bk) = buffer_km {
            let r = (sx(p.lon + bk / (111.32 * p.lat.to_radians().cos())) - sx(p.lon)).abs();
            svg += &format!("<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"{:.1}\" fill=\"#3b82f6\" fill-opacity=\"0.15\" stroke=\"#2563eb\" stroke-dasharray=\"5 4\"/>", sx(p.lon), sy(p.lat), r);
        }
        let color = match p.value { Some(v) if vmax > vmin => format!("hsl({:.0},80%,45%)", 120.0 - 120.0 * (v - vmin) / (vmax - vmin)), _ => "#dc2626".to_string() };
        let label = match p.value { Some(v) => format!("{} ({})", esc(&p.name), v), None => esc(&p.name) };
        svg += &format!("<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"7\" fill=\"{}\" stroke=\"#fff\" stroke-width=\"2\"/><text x=\"{:.1}\" y=\"{:.1}\" font-size=\"13\" fill=\"#1a1a2e\">{}</text>", sx(p.lon), sy(p.lat), color, sx(p.lon) + 10.0, sy(p.lat) + 4.0, label);
    }
    svg += &format!("<text x=\"{}\" y=\"36\" font-size=\"14\" font-weight=\"bold\" text-anchor=\"middle\" fill=\"#1a1a2e\">N ↑</text></svg>", w - 40.0);
    let out_svg = pos.get(1).map(|s| s.to_string());
    if let Some(ref o) = out_svg { let _ = fs::write(o, &svg); }
    let verdict = if findings.iter().any(|f| f.contains("\"fail\"")) { "fail" } else if findings.is_empty() { "pass" } else { "warn" };
    println!("{{\"verdict\":\"{}\",\"points\":{},\"bbox\":{{\"minLat\":{},\"maxLat\":{},\"minLon\":{},\"maxLon\":{}}},\"nearest\":[{}],\"clusters\":{},\"bufferKm\":{},\"findings\":[{}],\"svg\":{},\"svgBytes\":{}}}",
        verdict, pts.len(), min_lat, max_lat, min_lon, max_lon, nearest_json, clusters_json,
        buffer_km.map(|b| b.to_string()).unwrap_or("null".into()), findings.join(","),
        out_svg.map(|o| format!("\"{}\"", o)).unwrap_or("null".into()), svg.len());
    if verdict == "fail" { exit(1); }
}
