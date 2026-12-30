const { chromium } = require("playwright-core");

const BASE = process.argv[2] || "https://localhost";
const SIZES = [[1920, 1080], [1366, 768], [1224, 839], [1024, 768], [768, 1024], [390, 844]];
const POOL = ["weather", "brief", "clock", "system_health", "reminder", "home_lights", "appliance_cycle", "defense_status", "defense_incidents", "people_seen", "backup_status", "network_devices", "rain_soon", "moon_tonight", "pollen", "timers", "day_agenda", "team_health", "notice", "mesh_nodes"];
let seed = Number(process.argv[3] || 11);
const rnd = () => (seed = (seed * 1664525 + 1013904223) % 4294967296) / 4294967296;

async function inject(page, ids) {
  return page.evaluate(async (list) => {
    const original = NuxivaDesk.render;
    const items = list.map((id, i) => ({ id, key: `${id}:${i}`, size: "m", tone: "cyan", priority: 40 + (i % 5) * 10, essential: i % 4 === 0, data: {}, rev: 1, screen: 0 }));
    NuxivaDesk.render = () => original(items);
    await original(items);
    await new Promise((done) => setTimeout(done, 6000));
    const live = [...document.querySelectorAll("body > .desk > .widget, .desk .widget")].filter((e) => !e.classList.contains("hidden") && !e.classList.contains("leave"));
    const boxes = live.map((e) => {
      const m = new DOMMatrixReadOnly(getComputedStyle(e).transform === "none" ? undefined : getComputedStyle(e).transform);
      const r = e.getBoundingClientRect();
      return { n: e.className.split(" ")[2], x: r.x, y: r.y, w: e.offsetWidth, h: e.offsetHeight, tx: m.m41 };
    });
    const hits = [];
    for (let i = 0; i < boxes.length; i++) {
      for (let j = i + 1; j < boxes.length; j++) {
        const a = boxes[i], b = boxes[j];
        const w = Math.min(a.x + a.w, b.x + b.w) - Math.max(a.x, b.x), h = Math.min(a.y + a.h, b.y + b.h) - Math.max(a.y, b.y);
        if (w > 2 && h > 2) hits.push(`${a.n} x ${b.n} ${Math.round(w)}x${Math.round(h)}`);
      }
    }
    return { shown: boxes.length, hits };
  }, ids);
}

(async () => {
  const browser = await chromium.launch({ executablePath: process.env.CHROME || "C:/Program Files/Google/Chrome/Application/chrome.exe", headless: true });
  let failures = 0;
  for (const [w, h] of SIZES) {
    for (const n of [4, 8, 12]) {
      const ctx = await browser.newContext({ ignoreHTTPSErrors: true, viewport: { width: w, height: h }, locale: "it-IT" });
      const page = await ctx.newPage();
      await page.goto(BASE + "/");
      await page.waitForFunction(() => window.NuxivaDesk && document.querySelector(".desk"), null, { timeout: 30000 });
      await page.waitForTimeout(8000);
      const ids = [...POOL].sort(() => rnd() - 0.5).slice(0, n);
      const res = await inject(page, ids);
      if (res.hits.length) failures++;
      console.log(`${w}x${h} n=${n} shown=${res.shown} ${res.hits.length ? "OVERLAP " + JSON.stringify(res.hits) : "ok"}`);
      if (n === 8) await page.screenshot({ path: `desk_${w}x${h}.png` });
      await ctx.close();
    }
  }
  await browser.close();
  process.exit(failures ? 1 : 0);
})();
