(() => {
  const obj = (v) => (v && typeof v === "object" ? v : {});
  const LEVELS = new Set(["failed", "overdue", "never"]);

  function view(d, ctx) {
    const data = obj(d);
    return { level: LEVELS.has(data.level) ? data.level : "", last: ctx.stamp(data.last), failed: ctx.stamp(data.failed), count: Math.max(0, ctx.num(data.count) ?? 0),
      size: Math.max(0, ctx.num(data.size) ?? 0), hours: Math.max(0, ctx.num(data.hours) ?? 0), verified: data.verified === true };
  }

  const mb = (ctx, bytes) => ctx.fmt(bytes / 1048576, { maximumFractionDigits: bytes < 10485760 ? 1 : 0 });

  NuxivaDesk.register("backup_status", {
    headline(d, ctx) {
      const v = view(d, ctx);
      return v.level ? { text: ctx.t(`say_${v.level}`, { ago: v.last ? ctx.ago(v.last) : "" }), tone: v.level === "failed" ? "bad" : "warn" } : "";
    },
    render(el, d, ctx) {
      const v = view(d, ctx);
      const head = ctx.head({ icon: "shield", label: ctx.t("label"), chip: v.level ? ctx.t(`chip_${v.level}`) : "" });
      if (!v.level) { el.innerHTML = `${head}${ctx.empty(ctx.t("none"))}`; return; }
      el.innerHTML = `${head}
        <div class="bs-hero ${v.level}">
          <span class="bs-orb" aria-hidden="true">${ctx.icon(v.level === "failed" ? "alert" : "clock")}</span>
          <span class="bs-text"><b>${ctx.esc(v.last ? ctx.t("last", { ago: ctx.ago(v.last) }) : ctx.t("no_copy"))}</b><small>${ctx.esc(ctx.t(`hint_${v.level}`))}</small></span>
        </div>
        <dl class="bs-facts wk-more">
          ${v.failed ? `<div><dt>${ctx.esc(ctx.t("failed_at"))}</dt><dd class="mono">${ctx.esc(ctx.when(v.failed, { weekday: "short", hour: "2-digit", minute: "2-digit" }))}</dd></div>` : ""}
          <div><dt>${ctx.esc(ctx.t("kept"))}</dt><dd class="mono">${ctx.esc(ctx.count("copies", v.count))} · ${ctx.esc(mb(ctx, v.size))} MB</dd></div>
          ${v.hours ? `<div><dt>${ctx.esc(ctx.t("every"))}</dt><dd class="mono">${ctx.esc(ctx.count("hours", v.hours))}</dd></div>` : ""}
          ${v.last ? `<div><dt>${ctx.esc(ctx.t("seal"))}</dt><dd>${ctx.esc(ctx.t(v.verified ? "sealed" : "unsealed"))}</dd></div>` : ""}
        </dl>
        <button type="button" class="wk-btn bs-now">${ctx.icon("refresh")}${ctx.esc(ctx.t("now"))}</button>`;
      const btn = el.querySelector(".bs-now");
      btn.onclick = (e) => {
        e.stopPropagation();
        btn.disabled = true;
        btn.classList.add("busy");
        fetch("/api/backup", { method: "POST" }).then((r) => r.ok).catch(() => false).then((ok) => {
          btn.classList.remove("busy");
          btn.classList.toggle("done", ok);
          btn.disabled = ok;
          btn.lastChild.textContent = ctx.t(ok ? "made" : "retry");
        });
      };
    },
  });
})();
