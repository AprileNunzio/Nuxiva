(() => {
  const TOPICS = { mail: "mail", agenda: "calendar", reminders: "bell", timers: "timer", alerts: "shield", updates: "download" };

  const topic = (d) => {
    const t = d && typeof d === "object" ? d.topic : "";
    return Object.hasOwn(TOPICS, t) ? t : "alerts";
  };

  NuxivaDesk.register("all_clear", {
    headline(d, ctx) {
      return { text: ctx.t(`say_${topic(d)}`), tone: "ok" };
    },
    render(el, d, ctx) {
      const t = topic(d);
      el.innerHTML = `<div class="ac-wrap" role="status">
          <span class="ac-badge" aria-hidden="true"><span class="ac-icon">${ctx.icon(TOPICS[t])}</span><svg class="ac-tick" viewBox="0 0 24 24"><path d="M6 12.5l4 4 8-9"/></svg></span>
          <span class="ac-text"><b>${ctx.esc(ctx.t(`title_${t}`))}</b><small class="wk-more">${ctx.esc(ctx.t(`hint_${t}`))}</small></span>
        </div>`;
    },
  });
})();
