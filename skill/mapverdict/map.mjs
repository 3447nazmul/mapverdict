#!/usr/bin/env node
// Tiny GIS engine prototype. Zero dependencies.
// GeoJSON/CSV points in -> SVG map + spatial report JSON out.
// Usage: node map.mjs <data.geojson|data.csv> [out.svg]
//        node map.mjs --distance lat1,lon1 lat2,lon2
// Exit 0 ok, 1 fail, 2 usage/unreadable.
import { readFileSync, writeFileSync } from 'node:fs';
const R = 6371; // km
const haversine = (a, b) => {
  const dLat = (b[0] - a[0]) * Math.PI / 180, dLon = (b[1] - a[1]) * Math.PI / 180;
  const s = Math.sin(dLat / 2) ** 2 + Math.cos(a[0] * Math.PI / 180) * Math.cos(b[0] * Math.PI / 180) * Math.sin(dLon / 2) ** 2;
  return 2 * R * Math.asin(Math.sqrt(s));
};
const args = process.argv.slice(2);
if (args[0] === '--distance') {
  const p = args[1].split(',').map(Number), q = args[2].split(',').map(Number);
  console.log(JSON.stringify({ distanceKm: +haversine(p, q).toFixed(2) }));
  process.exit(0);
}
const optVal = (name) => { const i = args.indexOf(name); return i >= 0 ? +args[i + 1] : null; };
const bufferKm = optVal('--buffer'), clusterKm = optVal('--cluster');
const [file, outSvg] = args.filter(a => !a.startsWith('--') && a !== String(bufferKm) && a !== String(clusterKm));
if (!file) { console.error('usage: node map.mjs <data.geojson|data.csv> [out.svg]'); process.exit(2); }
let raw; try { raw = readFileSync(file, 'utf8'); } catch (e) { console.error(e.message); process.exit(2); }
const points = [], polygons = [], findings = [];
if (file.endsWith('.csv')) {
  const lines = raw.trim().split(/\r?\n/), head = lines[0].split(',').map(s => s.trim().toLowerCase());
  const li = head.indexOf('lat'), lo = head.indexOf('lon'), ni = head.indexOf('name'), vi = head.indexOf('value');
  if (li < 0 || lo < 0) { console.error('CSV needs lat,lon columns'); process.exit(2); }
  lines.slice(1).forEach((l, i) => {
    const c = l.split(','); const lat = +c[li], lon = +c[lo];
    if (!Number.isFinite(lat) || !Number.isFinite(lon)) findings.push({ level: 'fail', rule: 'bad-coordinate', message: `Row ${i + 2} has non-numeric lat/lon.` });
    else points.push({ name: ni >= 0 ? c[ni] : `P${i + 1}`, lat, lon, value: vi >= 0 ? +c[vi] : null });
  });
} else {
  let gj; try { gj = JSON.parse(raw); } catch (e) { console.error('bad JSON: ' + e.message); process.exit(2); }
  const feats = gj.type === 'FeatureCollection' ? gj.features : [gj];
  for (const f of feats) {
    const g = f.geometry || f, name = f.properties?.name || 'feature';
    if (g.type === 'Point') points.push({ name, lon: g.coordinates[0], lat: g.coordinates[1], value: f.properties?.value ?? null });
    else if (g.type === 'Polygon') polygons.push({ name, ring: g.coordinates[0].map(([lon, lat]) => ({ lat, lon })) });
    else findings.push({ level: 'warn', rule: 'unsupported-geometry', message: `${name}: ${g.type} not drawn yet.` });
  }
}
for (const p of points) {
  if (Math.abs(p.lat) > 90 || Math.abs(p.lon) > 180)
    findings.push({ level: 'fail', rule: 'coordinate-out-of-range', message: `${p.name} lat/lon out of range (swapped?).` });
  if (Math.abs(p.lat) > 60 && Math.abs(p.lon) < 90)
    findings.push({ level: 'warn', rule: 'maybe-swapped', message: `${p.name} looks like lat/lon may be swapped.` });
}
const all = [...points, ...polygons.flatMap(p => p.ring)];
if (!all.length) { console.log(JSON.stringify({ verdict: 'fail', findings: [{ level: 'fail', rule: 'no-data', message: 'No points or polygons found.' }] })); process.exit(1); }
const minLat = Math.min(...all.map(p => p.lat)), maxLat = Math.max(...all.map(p => p.lat));
const minLon = Math.min(...all.map(p => p.lon)), maxLon = Math.max(...all.map(p => p.lon));
const center = [(minLat + maxLat) / 2, (minLon + maxLon) / 2];
// polygon area (shoelace on equirectangular km) + point-in-polygon
const toKm = p => [(p.lon - center[1]) * 111.32 * Math.cos(center[0] * Math.PI / 180), (p.lat - center[0]) * 110.57];
const areas = polygons.map(poly => {
  const pts = poly.ring.map(toKm); let a = 0;
  for (let i = 0; i < pts.length - 1; i++) a += pts[i][0] * pts[i + 1][1] - pts[i + 1][0] * pts[i][1];
  return { name: poly.name, areaKm2: +Math.abs(a / 2).toFixed(3) };
});
const inPoly = (p, ring) => { let inside = false;
  for (let i = 0, j = ring.length - 1; i < ring.length; j = i++) {
    const xi = ring[i].lon, yi = ring[i].lat, xj = ring[j].lon, yj = ring[j].lat;
    if (((yi > p.lat) !== (yj > p.lat)) && (p.lon < (xj - xi) * (p.lat - yi) / (yj - yi) + xi)) inside = !inside;
  } return inside; };
const containment = points.map(p => ({ name: p.name, inside: polygons.filter(poly => inPoly(p, poly.ring)).map(poly => poly.name) }));
// nearest neighbour distances
const nearest = points.map((p, i) => {
  let best = null;
  points.forEach((q, j) => { if (i !== j) { const d = haversine([p.lat, p.lon], [q.lat, q.lon]); if (!best || d < best.km) best = { to: q.name, km: +d.toFixed(2) }; } });
  return { name: p.name, nearest: best };
});
// clustering (single-linkage within clusterKm)
let clusters = null;
if (clusterKm) {
  const parent = points.map((_, i) => i);
  const find = i => parent[i] === i ? i : (parent[i] = find(parent[i]));
  points.forEach((p, i) => points.forEach((q, j) => {
    if (haversine([p.lat, p.lon], [q.lat, q.lon]) <= clusterKm) parent[find(i)] = find(j);
  }));
  const groups = {};
  points.forEach((p, i) => (groups[find(i)] ||= []).push(p.name));
  clusters = Object.values(groups);
}
// SVG render
const W = 900, H = 640, PAD = 70;
const dLat = Math.max(maxLat - minLat, 0.01) * 0.08, dLon = Math.max(maxLon - minLon, 0.01) * 0.08;
const sx = lon => PAD + (lon - (minLon - dLon)) / Math.max(maxLon - minLon + 2 * dLon, 1e-9) * (W - PAD * 2);
const sy = lat => H - PAD - (lat - (minLat - dLat)) / Math.max(maxLat - minLat + 2 * dLat, 1e-9) * (H - PAD * 2);
const esc = s => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;');
let svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${W}" height="${H}" viewBox="0 0 ${W} ${H}" font-family="sans-serif"><rect width="${W}" height="${H}" fill="#f0f9ff"/>`;
for (let i = 0; i <= 4; i++) {
  const lon = minLon + (maxLon - minLon) * i / 4, lat = minLat + (maxLat - minLat) * i / 4;
  svg += `<line x1="${sx(lon)}" y1="${PAD}" x2="${sx(lon)}" y2="${H - PAD}" stroke="#bae6fd"/><text x="${sx(lon)}" y="${H - PAD + 18}" font-size="11" text-anchor="middle" fill="#0369a1">${lon.toFixed(3)}°E</text>`;
  svg += `<line x1="${PAD}" y1="${sy(lat)}" x2="${W - PAD}" y2="${sy(lat)}" stroke="#bae6fd"/><text x="${PAD - 6}" y="${sy(lat) + 4}" font-size="11" text-anchor="end" fill="#0369a1">${lat.toFixed(3)}°N</text>`;
}
for (const poly of polygons)
  svg += `<polygon points="${poly.ring.map(p => sx(p.lon) + ',' + sy(p.lat)).join(' ')}" fill="#22c55e" fill-opacity="0.25" stroke="#15803d" stroke-width="2"/><text x="${sx(poly.ring[0].lon)}" y="${sy(poly.ring[0].lat) - 8}" font-size="13" font-weight="bold" fill="#14532d">${esc(poly.name)}</text>`;
const vals = points.map(p => p.value).filter(Number.isFinite);
const vMin = Math.min(...vals), vMax = Math.max(...vals);
const colorFor = v => !Number.isFinite(v) ? '#dc2626' : `hsl(${120 - 120 * (v - vMin) / Math.max(vMax - vMin, 1e-9)},80%,45%)`;
for (const p of points) {
  if (bufferKm) {
    const rPx = Math.abs(sx(p.lon + bufferKm / (111.32 * Math.cos(p.lat * Math.PI / 180))) - sx(p.lon));
    svg += `<circle cx="${sx(p.lon)}" cy="${sy(p.lat)}" r="${rPx}" fill="#3b82f6" fill-opacity="0.15" stroke="#2563eb" stroke-dasharray="5 4"/>`;
  }
  svg += `<circle cx="${sx(p.lon)}" cy="${sy(p.lat)}" r="7" fill="${colorFor(p.value)}" stroke="#fff" stroke-width="2"/><text x="${sx(p.lon) + 10}" y="${sy(p.lat) + 4}" font-size="13" fill="#1a1a2e">${esc(p.name)}${Number.isFinite(p.value) ? ' (' + p.value + ')' : ''}</text>`;
}
svg += `<text x="${W - 40}" y="36" font-size="14" font-weight="bold" text-anchor="middle" fill="#1a1a2e">N ↑</text></svg>`;
if (outSvg) writeFileSync(outSvg, svg);
const verdict = findings.some(f => f.level === 'fail') ? 'fail' : findings.length ? 'warn' : 'pass';
console.log(JSON.stringify({ verdict, points: points.length, polygons: polygons.length,
  bbox: { minLat, maxLat, minLon, maxLon }, center, areas, containment, nearest, clusters, bufferKm, findings,
  svg: outSvg || null, svgBytes: Buffer.byteLength(svg) }, null, 2));
process.exit(verdict === 'fail' ? 1 : 0);
