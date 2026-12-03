(() => {
  const obj = (v) => (v && typeof v === "object" ? v : {});

  function view(d, ctx) {
    const data = obj(d);
    return { event: data.level === "new" ? "new" : data.level === "full" ? "full" : "", light: Math.min(100, Math.max(0, ctx.num(data.illumination) ?? 0)),
      clear: data.clear === true ? true : data.clear === false ? false : null, next: ctx.str(data.next, 10) };
  }

  NuxivaDesk.register("moon_tonight", {
    headline(d, ctx) {
      const v = view(d, ctx);
      return v.event ? ctx.t(`say_${v.event}`) : "";
    },
    render(el, d, ctx) {
      const v = view(d, ctx);
      if (!v.event) { el.innerHTML = ctx.empty(ctx.t("none")); return; }
      const sky = v.clear === null ? "" : ctx.t(v.clear ? "sky_clear" : "sky_cloudy");
      const next = /^\d{4}-\d{2}-\d{2}$/.test(v.next) ? ctx.when(`${v.next}T12:00:00`, { day: "numeric", month: "long" }) : "";
      el.innerHTML = `<div class="mt-hero ${v.event}">
          <span class="mt-sky" aria-hidden="true"><i class="s1"></i><i class="s2"></i><i class="s3"></i><i class="s4"></i><b class="mt-moon"></b></span>
          <span class="mt-text"><b>${ctx.esc(ctx.t(`title_${v.event}`))}</b><small>${ctx.esc([`${Math.round(v.light)}%`, sky].filter(Boolean).join(" · "))}</small>
            ${next ? `<small class="wk-more">${ctx.esc(ctx.t(`next_${v.event}`, { date: next }))}</small>` : ""}</span>
        </div>`;
    },
  });
})();
