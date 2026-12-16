---
name: mapverdict
description: Map CSV (name,lat,lon,value) or GeoJSON data into an SVG map with spatial analysis - distances, polygon areas, point-in-polygon, nearest neighbour, buffer, clustering, choropleth colours. Use when a user wants locations mapped, distances measured, or areas analysed without heavy GIS software.
---

# Tiny GIS

Zero dependencies, offline.

```bash
mapverdict (Rust binary) or node map.mjs data.csv map.svg --buffer 5 --cluster 20
mapverdict (Rust binary) or node map.mjs area.geojson map.svg
mapverdict (Rust binary) or node map.mjs --distance 23.8103,90.4125 22.3569,91.7832
```

Exit 0 ok, 1 fail, 2 unreadable. Warns on swapped lat/lon.
MCP: node mcp-server.mjs, tool map_data.
