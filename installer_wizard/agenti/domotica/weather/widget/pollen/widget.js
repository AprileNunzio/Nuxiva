(() => {
  const KINDS = Object.freeze(["alder", "birch", "grass", "olive", "mugwort", "ragweed"]);
  const LEVELS = Object.freeze([
    { max: 10, key: "level_low", state: "ok" },
    { max: 50, key: "level_medium", state: "warn" },
    { max: Infinity, key: "level_high", state: "bad" },
  ]);
  const level = (v) => LEVELS.find((l) => v < l.max);

  function read(d, ctx) {
    const data = d && typeof d === "object" ? d : {};
    return KINDS.map((kind) => ({ kind, value: ctx.num(data[kind]) })).filter((x) => x.value !== null && x.value >= 0);
  }

  NuxivaDesk.register("pollen", {
    headline(d, ctx) {
      const worst = read(d, ctx).sort((a, b) => b.value - a.value)[0];
      if (!worst || worst.value < 10) return "";
      return { text: ctx.t("say_pollen", { kind: ctx.t(`kind_${worst.kind}`), level: ctx.t(level(worst.value).key) }) };
    },
    render(el, d, ctx) {
      const items = read(d, ctx).sort((a, b) => b.value - a.value);
      if (!items.length) {
        el.innerHTML = `${ctx.head({ icon: "leaf", label: ctx.t("label") })}${ctx.empty(ctx.t("nothing"))}`;
        return;
      }
      const top = level(items[0].value);
      const rows = items.map((x) => {
        const l = level(x.value);
        return `<li class="pl-row ${l.state}"><span>${ctx.esc(ctx.t(`kind_${x.kind}`))}</span><b>${ctx.esc(ctx.fmt(x.value, { maximumFractionDigits: 0 }))}</b><small>${ctx.esc(ctx.t(l.key))}</small></li>`;
      }).join("");
      el.innerHTML = `${ctx.head({ icon: "leaf", label: ctx.t("label"), chip: ctx.t(top.key), state: top.state })}<ul class="pl-list">${rows}</ul>`;
    },
  });
})();
