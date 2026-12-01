(() => {
  const ICON = { cpu: "cpu", memory: "memory", disk: "server", temperature: "therm", swap: "memory", gpu: "chip", vram: "chip" };
  const LIMIT = { temperature: [70, 82], disk: [85, 95] };
  const KEEP = 40;

  const spark = (h) => {
    if (h.length < 2) return "";
    const pts = h.map((v, i) => `${((i / (h.length - 1)) * 100).toFixed(1)},${(22 - (v / 100) * 20).toFixed(1)}`);
    return `<svg class="sh-spark" viewBox="0 0 100 24" preserveAspectRatio="none" aria-hidden="true"><polyline points="${pts.join(" ")}"/></svg>`;
  };

  const chart = (series) => {
    const line = (h) => h.map((v, i) => `${((i / (KEEP - 1)) * 300).toFixed(1)},${(58 - (v / 100) * 54).toFixed(1)}`).join(" ");
    return `<svg class="sh-chart" viewBox="0 0 300 60" preserveAspectRatio="none" aria-hidden="true">${[25, 50, 75].map((g) => `<line x1="0" x2="300" y1="${58 - g * 0.54}" y2="${58 - g * 0.54}" class="grid"/>`).join("")}
      ${series.filter(([h]) => h.length > 1).map(([h, cls]) => `<polyline class="${cls}" transform="translate(${(((KEEP - h.length) / (KEEP - 1)) * 300).toFixed(1)} 0)" points="${line(h)}"/>`).join("")}</svg>`;
  };

  const more = (raw, hist, ctx) => {
    const d = raw && typeof raw === "object" ? raw : {};
    const load = ctx.num(d.load), swap = ctx.num(d.swap), pressure = ctx.num(d.pressure), cores = Math.floor(ctx.num(d.cores) || 0);
    const stat = (icon, label, value, s = "") => `<div class="sh-stat${s ? ` ${s}` : ""}">${ctx.icon(icon)}<span><small>${ctx.esc(label)}</small><b class="mono">${ctx.esc(value)}</b></span></div>`;
    const stats = [
      load !== null ? stat("gauge", ctx.t("load"), `${ctx.fmt(load, { maximumFractionDigits: 2 })}${cores ? ` · ${cores} ${ctx.t("cores")}` : ""}`, load >= 1 ? "warn" : "") : "",
      swap !== null ? stat("memory", ctx.t("swap"), `${Math.round(swap)}%`, swap > 40 ? "warn" : "") : "",
      pressure !== null ? stat("trend", ctx.t("pressure"), `${Math.round(pressure)}%`, d.high === true ? "bad" : pressure >= 70 ? "warn" : "") : "",
    ].join("");
    const cpu = hist.cpu || [], mem = hist.memory || [];
    const graph = cpu.length > 2 || mem.length > 2;
    if (!graph && !stats) return "";
    return `<div class="wk-more sh-more">${graph ? `${chart([[cpu, "c"], [mem, "r"]])}<div class="sh-legend"><span class="c">${ctx.esc(ctx.t("res_cpu"))}</span><span class="r">${ctx.esc(ctx.t("res_memory"))}</span></div>` : ""}
      ${stats ? `<div class="sh-stats">${stats}</div>` : ""}</div>`;
  };

  NuxivaDesk.register("system_health", {
    headline(d, ctx) {
      const data = d && typeof d === "object" ? d : {};
      const nums = {};
      for (const row of ctx.arr(data.items, 12)) {
        if (!row || typeof row !== "object") continue;
        const v = parseFloat(String(row.value ?? "").replace(",", "."));
        if (Number.isFinite(v)) nums[String(row.id ?? row.label ?? "").toLowerCase()] = v;
      }
      const keys = Object.keys(nums);
      if (!keys.length) return "";
      if ((nums.temperature ?? nums.temp ?? 0) >= 80) return { text: ctx.t("say_hot"), tone: "bad" };
      if (keys.some((k) => k !== "temperature" && k !== "temp" && nums[k] >= 90)) return { text: ctx.t("say_tired"), tone: "warn" };
      return { text: ctx.t("say_ok"), tone: "ok" };
    },
    render(el, raw, ctx) {
      const d = raw && typeof raw === "object" ? raw : {};
      const items = ctx.arr(d.items, 8).filter((i) => i && typeof i === "object").map((i) => {
        const id = ctx.str(i.id, 20).toLowerCase();
        const pct = ctx.num(i.percent);
        return { id, label: ICON[id] && ["cpu", "memory", "disk", "temperature"].includes(id) ? ctx.t(`res_${id}`) : ctx.pick(i, ["label", "name", "id"], 40), value: ctx.str(i.value, 20), pct: pct === null ? null : ctx.pct(pct) };
      }).filter((i) => i.label);
      const hist = el._shHist || (el._shHist = {});
      const level = (i) => {
        if (i.pct === null) return "";
        const [warn, bad] = LIMIT[i.id] || [75, 90];
        return i.pct >= bad ? "bad" : i.pct >= warn ? "warn" : "";
      };
      for (const i of items) if (i.pct !== null) { const h = hist[i.id || i.label] || (hist[i.id || i.label] = []); if (h.at(-1) !== i.pct || h.length < 2) h.push(i.pct); if (h.length > KEEP) h.shift(); }
      const worst = items.some((i) => level(i) === "bad") ? "bad" : items.some((i) => level(i) === "warn") ? "warn" : items.length ? "ok" : "";
      el.innerHTML = `${ctx.head({ icon: "gauge", label: ctx.t("label"), title: ctx.t("title"), chip: worst ? ctx.t(`v_${worst}`) : "", state: worst, live: items.length > 0 })}
        ${items.length ? `<ul class="sh-list">${items.map((i) => {
          const s = level(i);
          const h = hist[i.id || i.label] || [];
          const trend = h.length >= 4 ? h.at(-1) - h.at(-4) : 0;
          return `<li class="sh-row${s ? ` ${s}` : ""}"><span class="sh-ic">${ctx.icon(ICON[i.id] || "chip")}</span>
            <span class="sh-main"><span class="sh-top"><b>${ctx.esc(i.label)}</b><span class="sh-val mono">${ctx.esc(i.value || (i.pct === null ? "—" : `${Math.round(i.pct)}%`))}${Math.abs(trend) >= 5 ? `<em class="${trend > 0 ? "up" : "down"}">${trend > 0 ? "▲" : "▼"}</em>` : ""}</span></span>
              ${i.pct !== null ? ctx.bar(i.pct, s) : ""}</span>${spark(h)}</li>`;
        }).join("")}</ul>${more(d.detail, hist, ctx)}` : ctx.empty(ctx.t("unavailable"))}`;
    },
  });
})();
