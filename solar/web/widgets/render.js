(function () {
  function el(tag, cls, text) {
    const node = document.createElement(tag);
    if (cls) node.className = cls;
    if (text !== undefined) node.textContent = text;
    return node;
  }

  function seconds(ms) {
    return Math.max(0, Math.ceil(ms / 1000));
  }

  function duration(totalSeconds) {
    const s = Math.floor(totalSeconds);
    const d = Math.floor(s / 86400);
    const h = Math.floor((s % 86400) / 3600);
    const m = Math.floor((s % 3600) / 60);
    return (d ? d + "d " : "") + h + "h " + m + "m";
  }

  function row(label, value) {
    const line = el("div", "kv");
    line.append(el("span", "k", label), el("span", "v", value));
    return line;
  }

  const bodies = {
    clock(ctx) {
      const wrap = el("div", "value", new Date().toLocaleTimeString(ctx.locale, { hour: "2-digit", minute: "2-digit", second: "2-digit" }));
      const date = el("div", "sub", new Date().toLocaleDateString(ctx.locale, { weekday: "long", day: "numeric", month: "long", year: "numeric" }));
      return [wrap, date];
    },
    system(ctx) {
      const s = ctx.data && ctx.data.system;
      if (!s) return [el("div", "sub", ctx.t("data.waiting"))];
      const lines = [row(ctx.t("system.os"), s.os)];
      if (s.uptime_s !== null) lines.push(row(ctx.t("system.uptime"), duration(s.uptime_s)));
      if (s.load1 !== null) lines.push(row(ctx.t("system.load"), s.load1.toFixed(2)));
      if (s.mem_total_kib && s.mem_available_kib !== null) {
        const used = Math.round(((s.mem_total_kib - s.mem_available_kib) / s.mem_total_kib) * 100);
        lines.push(row(ctx.t("system.memory"), used + "%"));
      }
      return lines;
    },
    nodes(ctx) {
      const nodes = ctx.data ? ctx.data.nodes : [];
      if (!nodes.length) return [el("div", "sub", ctx.t("nodes.none"))];
      return nodes.map((n) => row(n.id.slice(0, 12), ctx.t("node.state." + n.state)));
    },
    memory(ctx) {
      const m = ctx.data && ctx.data.memory;
      if (!m) return [el("div", "sub", ctx.t("data.waiting"))];
      return [row(ctx.t("memory.entries"), String(m.entries)), row(ctx.t("memory.pending"), String(m.pending))];
    },
    events(ctx) {
      const events = ctx.data ? ctx.data.events : [];
      if (!events.length) return [el("div", "sub", ctx.t("events.none"))];
      return events.slice(0, 8).map((e) => {
        const time = new Date(e.at_ms).toLocaleTimeString(ctx.locale);
        return row(time, e.topic);
      });
    },
  };

  function build(widget) {
    const card = el("article", "card");
    card.dataset.id = widget.id;
    const p = widget.placement;
    card.style.gridColumn = p.col + 1 + " / span " + p.width;
    card.style.gridRow = p.row + 1 + " / span " + p.height;
    card.append(el("h2", "title"), el("div", "body"));
    const meta = el("div", "meta");
    meta.append(el("span", "state"), el("span", "left"));
    const meter = el("div", "meter");
    meter.append(document.createElement("i"));
    card.append(meta, meter);
    return card;
  }

  function update(card, widget, ctx) {
    const phase = widget.phase;
    const always = widget.hidden_ms === 0;
    card.classList.toggle("off", !phase.visible);
    card.querySelector(".title").textContent = ctx.t(widget.title_key);
    const render = bodies[widget.kind];
    card.querySelector(".body").replaceChildren(...(render ? render(ctx) : []));
    card.querySelector(".state").textContent = ctx.t(phase.visible ? "state.visible" : "state.hidden");
    card.querySelector(".left").textContent = always
      ? ctx.t("state.always")
      : ctx.t("state.remaining").replace("{s}", String(seconds(phase.remaining_ms)));
    const span = phase.visible ? widget.visible_ms : widget.hidden_ms;
    const ratio = always ? 1 : Math.min(1, Math.max(0, phase.remaining_ms / span));
    card.querySelector(".meter>i").style.transform = "scaleX(" + ratio + ")";
  }

  window.SolarRender = {
    sync(stage, snapshot, ctx) {
      const known = new Map();
      for (const card of stage.children) known.set(card.dataset.id, card);
      const ids = new Set(snapshot.widgets.map((w) => w.id));
      for (const [id, card] of known) if (!ids.has(id)) card.remove();
      for (const widget of snapshot.widgets) {
        let card = known.get(widget.id);
        if (!card) {
          card = build(widget);
          stage.append(card);
        }
        update(card, widget, ctx);
      }
    },
    reset(stage) {
      stage.replaceChildren();
    },
  };
})();
