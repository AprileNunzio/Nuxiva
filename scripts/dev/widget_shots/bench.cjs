const { chromium } = require("playwright");
const base = process.argv[2] || "http://127.0.0.1:8765";
const counts = (process.argv[3] || "9,24,48,96,200").split(",").map(Number);
const throttle = Number(process.argv[4] || 1);
const skip = new Set((process.argv[5] || "").split(",").filter(Boolean));
const W = Number(process.env.W || 1920), H = Number(process.env.H || 1080);
const PAGE = `<!doctype html><html lang="it"><head><meta charset="utf-8">
<link rel="stylesheet" href="/static/shared/nuxiva.css"><link rel="stylesheet" href="/static/display/display.css">
<link rel="stylesheet" href="/static/display/widget_tokens.css"><link rel="stylesheet" href="/static/display/hud.css">
<link rel="stylesheet" href="/static/display/widgets_hud.css"><link rel="stylesheet" href="/static/display/weather.css">
<link rel="stylesheet" href="/static/display/desk_touch.css"><link rel="stylesheet" href="/static/display/desk_simple.css">
<link rel="stylesheet" href="/static/display/desk_meta.css"><link rel="stylesheet" href="/static/display/desk_density.css">
<link rel="stylesheet" href="/static/display/widgets_flat.css">
<style>html,body{margin:0;background:#050811;color:#e8f1ff;height:100vh;overflow:hidden}</style></head>
<body><div class="desk" id="desk"></div>
<script type="module" src="/static/shared/i18n/runtime.js"></script>
<script src="/static/display/hud_icons.js"></script><script src="/static/display/desk_kit.js"></script>
<script src="/static/display/weather_icons.js"></script><script src="/static/display/weather_charts.js"></script>
<script src="/static/display/weather_hourly.js"></script><script src="/static/display/desk_simple.js"></script>
<script src="/static/display/desk_meta.js"></script><script src="/static/display/desk_density.js"></script>
<script src="/static/display/desk_grid.js"></script><script src="/static/display/gl_shared.js"></script><script src="/static/display/desk.js"></script>
<script>
window.frames_ = []; let last = 0;
(function f(t){ if (last) window.frames_.push(t - last); last = t; requestAnimationFrame(f); })(performance.now());
window.longs_ = 0; window.longMs_ = 0;
new PerformanceObserver((l) => l.getEntries().forEach((e) => { window.longs_++; window.longMs_ += e.duration; })).observe({ type: "longtask" });
window.stats_ = () => { const f = window.frames_.splice(0).sort((a,b)=>a-b); const avg = f.reduce((a,b)=>a+b,0)/Math.max(1,f.length);
  const r = { fps: Math.round(1000/avg), p95: +(f[Math.floor(f.length*0.95)]||0).toFixed(1), max: +(f[f.length-1]||0).toFixed(1), janks: f.filter((x)=>x>50).length, longs: window.longs_, longMs: Math.round(window.longMs_) };
  window.longs_ = 0; window.longMs_ = 0; return r; };
</script></body></html>`;
const pick = (m, k) => (m.metrics.find((x) => x.name === k) || {}).value || 0;
const snap = async (cdp) => { const m = await cdp.send("Performance.getMetrics");
  return { layouts: pick(m, "LayoutCount"), styles: pick(m, "RecalcStyleCount"), layoutMs: pick(m, "LayoutDuration") * 1000,
    styleMs: pick(m, "RecalcStyleDuration") * 1000, scriptMs: pick(m, "ScriptDuration") * 1000, taskMs: pick(m, "TaskDuration") * 1000,
    heapMB: pick(m, "JSHeapUsedSize") / 1048576, nodes: pick(m, "Nodes") }; };
const diff = (a, b) => ({ layouts: b.layouts - a.layouts, styles: b.styles - a.styles, layoutMs: Math.round(b.layoutMs - a.layoutMs),
  styleMs: Math.round(b.styleMs - a.styleMs), scriptMs: Math.round(b.scriptMs - a.scriptMs), taskMs: Math.round(b.taskMs - a.taskMs) });
(async () => {
  const catalog = (await (await fetch(`${base}/instances.json`)).json()).filter((i) => !skip.has(i.id));
  const browser = await chromium.launch({ args: ["--enable-precise-memory-info", "--js-flags=--expose-gc"] });
  const out = [];
  for (const n of counts) {
    const ctx = await browser.newContext({ viewport: { width: W, height: H }, deviceScaleFactor: 1 });
    const page = await ctx.newPage();
    await page.route(`${base}/bench`, (r) => r.fulfill({ contentType: "text/html", body: PAGE }));
    await page.route(/\/api\/desk\//, (r) => r.fulfill({ json: { ok: true } }));
    const cdp = await ctx.newCDPSession(page);
    await cdp.send("Performance.enable");
    await page.goto(`${base}/bench`);
    await page.waitForFunction(() => window.NuxivaDesk);
    await page.evaluate(() => window.NuxivaDesk.mount(document.getElementById("desk"), { quiet: true }));
    const list = Array.from({ length: n }, (_, i) => ({ ...catalog[i % catalog.length], key: `b:${i}` }));
    for (let i = 0; i < Math.min(n, catalog.length); i++) await page.evaluate((inst) => window.NuxivaDesk.render([inst]).catch(() => {}), list[i]);
    await page.evaluate(() => window.NuxivaDesk.render([]));
    await page.waitForTimeout(800);
    if (throttle > 1) await cdp.send("Emulation.setCPUThrottlingRate", { rate: throttle });
    let a = await snap(cdp);
    const t0 = Date.now();
    await page.evaluate(async (l) => { window.list_ = l; await window.NuxivaDesk.render(l); await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))); }, list);
    const mountMs = Date.now() - t0;
    let b = await snap(cdp);
    const mount = diff(a, b);
    await page.waitForTimeout(1500);
    await page.evaluate(() => window.stats_());
    a = await snap(cdp);
    await page.waitForTimeout(4000);
    const idle = await page.evaluate(() => window.stats_());
    b = await snap(cdp);
    const idleM = diff(a, b);
    a = await snap(cdp);
    await page.evaluate(() => { window.tick_ = 0; window.storm_ = setInterval(() => { window.tick_++;
      const l = window.list_.map((x, i) => (i % 5 === window.tick_ % 5 ? { ...x, data: { ...x.data, _t: window.tick_ } } : x));
      window.list_ = l; window.NuxivaDesk.render(l); }, 250); });
    await page.waitForTimeout(5000);
    await page.evaluate(() => clearInterval(window.storm_));
    const storm = await page.evaluate(() => window.stats_());
    b = await snap(cdp);
    const stormM = diff(a, b);
    await page.waitForTimeout(600);
    await page.evaluate(() => window.stats_());
    a = await snap(cdp);
    await page.evaluate(() => { window.list_ = [...window.list_].reverse(); window.NuxivaDesk.render(window.list_); });
    await page.waitForTimeout(1200);
    const move = await page.evaluate(() => window.stats_());
    b = await snap(cdp);
    const moveM = diff(a, b);
    await cdp.send("HeapProfiler.collectGarbage");
    const mem = await snap(cdp);
    const vis = await page.evaluate(() => document.querySelectorAll(".desk > .widget:not(.hidden)").length);
    const ctxs = await page.evaluate(() => document.querySelectorAll(".desk canvas").length);
    out.push({ n, visible: vis, canvases: ctxs, mountMs, mount, idle, idleM, storm, stormM, move, moveM, heapMB: +mem.heapMB.toFixed(1), nodes: mem.nodes });
    console.log(JSON.stringify(out[out.length - 1]));
    await ctx.close();
  }
  await browser.close();
})();
