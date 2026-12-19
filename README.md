# mapverdict — tiny GIS engine for AI agents

mapverdict is a tiny GIS engine in pure Rust with zero crates: one
430 KB binary turns a CSV of locations into an SVG map with buffer
circles, clusters and choropleth colours, plus a JSON spatial report
(distances, nearest neighbour, clusters). No QGIS (about 1.2 GB GUI),
no Python stack, no downloads, works offline.

## Quick start

```bash
cargo build --release
./target/release/mapverdict data.csv map.svg --buffer 5 --cluster 20
./target/release/mapverdict --distance 23.8103,90.4125 22.3569,91.7832
```

CSV columns: `name,lat,lon,value` (value optional, drives colours).
Exit 0 ok, 1 fail, 2 unreadable. Warns on swapped lat/lon.

## Honest limits

No basemap tiles (offline by design), no raster, simple projection,
CSV only in the Rust binary (the skill folder carries a Node version
with GeoJSON polygon area and point-in-polygon).

## Agent skill

`skill/mapverdict/SKILL.md` for Claude Code / Cursor / any agent.

Siblings: domverdict, flowverdict, floorverdict.
MIT © Md Nazmul Haque (Naz Neural Labs)
