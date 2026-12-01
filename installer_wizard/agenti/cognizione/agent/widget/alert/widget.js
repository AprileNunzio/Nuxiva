(() => {
  const LEVELS = { error: { icon: "error", state: "bad", role: "alert", live: true }, warning: { icon: "alert", state: "warn", role: "alert", live: false }, info: { icon: "info", state: "", role: "status", live: false } };
  const levelOf = (data) => (Object.hasOwn(LEVELS, data.level) ? data.level : "error");

  NuxivaDesk.register("alert", {
    headline(d, ctx) {
      const data = d && typeof d === "object" ? d : {};
      const level = levelOf(data);
      const text = ctx.pick(data, ["title", "message", "text"], 90) || ctx.t(`fallback_${level}`);
      return { text, tone: level === "error" ? "bad" : level === "warning" ? "warn" : "" };
    },
    render(el, d, ctx) {
      const data = d && typeof d === "object" ? d : {};
      const level = levelOf(data);
      const look = LEVELS[level];
      const title = ctx.pick(data, ["title", "message", "text"], 120) || ctx.t(`fallback_${level}`);
      const body = ctx.lines(ctx.pick(data, ["content", "detail", "description"], 1200), 8, 1200);
      const items = ctx.arr(data.items, 6).map((i) => (i && typeof i === "object" ? ctx.pick(i, ["label", "title", "name", "text"], 120) : ctx.str(i, 120))).filter(Boolean);
      const source = ctx.pick(data, ["source", "component", "service"], 40);
      const hint = ctx.pick(data, ["hint", "action", "fix"], 200);
      const times = Math.floor(ctx.num(data.count) || 0);
      const at = ctx.stamp(data.at ?? data.time);
      const meta = [source, at ? `${ctx.when(at)} · ${ctx.ago(at)}` : ""].filter(Boolean);
      const chip = times > 1 ? `×${times > 999 ? "999+" : times}` : level === "info" ? "" : ctx.t(`chip_${level}`);
      el.innerHTML = `${ctx.head({ icon: look.icon, label: ctx.t(`label_${level}`), chip, live: look.live, state: look.state })}
        <div class="wk-alert ${level}" role="${look.role}">
          <div class="wk-title">${ctx.esc(title)}</div>
          ${body.length ? `<div class="wk-sub wk-alert-body${body.length > 2 ? " wk-more" : ""}">${body.map(ctx.esc).join("<br>")}</div>` : ""}
          ${items.length ? `<ul class="wk-alert-items wk-more">${items.map((i) => `<li>${ctx.esc(i)}</li>`).join("")}</ul>` : ""}
          ${hint ? `<div class="wk-alert-hint">${ctx.icon("sparkle")}<span>${ctx.esc(hint)}</span></div>` : ""}
          ${meta.length ? `<div class="wk-alert-meta wk-more">${meta.map(ctx.esc).join('<span aria-hidden="true">·</span>')}</div>` : ""}
        </div>`;
    },
  });
})();
