(() => {
  const CHIP = { live: ["live", true], goal: ["goal", true], red: ["red", true], kickoff: ["kickoff", true], soon: ["soon", false],
    final: ["final", false], result: ["final", false], today: ["today", false], next: ["next", false] };
  const COLOR = /^[0-9a-f]{6}$/i;

  const team = (t, ctx) => {
    const o = t && typeof t === "object" ? t : {};
    const score = ctx.num(o.score);
    return { id: ctx.str(o.id, 40), name: ctx.pick(o, ["short", "name", "abbr"], 40), abbr: (ctx.pick(o, ["abbr", "short", "name"], 12) || "?").slice(0, 3).toUpperCase(),
      color: COLOR.test(ctx.str(o.color, 6)) ? ctx.str(o.color, 6) : "22c55e", alt: COLOR.test(ctx.str(o.alt, 6)) ? ctx.str(o.alt, 6) : "f8fafc",
      score: score === null ? 0 : Math.max(0, Math.floor(score)) };
  };

  const SOON = 18 * 3600;
  const flag = (t, side) => `<span class="sm-flag ${side}" style="--c1:#${t.color};--c2:#${t.alt}" aria-hidden="true"><svg viewBox="0 0 60 40"><defs><clipPath id="sm-cl-${side}"><path d="M2 4 Q16 0 30 4 T58 4 V36 Q44 40 30 36 T2 36 Z"/></clipPath></defs>
    <g clip-path="url(#sm-cl-${side})"><rect width="60" height="40" fill="var(--c1)"/><rect x="20" width="20" height="40" fill="var(--c2)"/><rect x="40" width="20" height="40" fill="var(--c1)" opacity=".82"/><rect width="60" height="40" fill="url(#sm-shine)"/></g></svg></span>`;

  function tonight(el, m, h, a, ctx) {
    const start = ctx.stamp(m.start);
    const days = Math.round((new Date(new Date(start * 1000).toDateString()) - new Date(new Date().toDateString())) / 86400000);
    const hour = new Date(start * 1000).getHours();
    const when = days >= 1 ? ctx.t("tomorrow") : hour >= 18 ? ctx.t("tonight") : ctx.t("today_cap");
    const league = ctx.str(m.league_name, 30) || ctx.t("football");
    el.innerHTML = `${ctx.head({ icon: "star", label: league, chip: ctx.ago(start), live: start - ctx.now() < 3600 })}
      <svg width="0" height="0" aria-hidden="true" style="position:absolute"><defs><linearGradient id="sm-shine" x1="0" x2="1"><stop offset="0" stop-color="#fff" stop-opacity="0"/><stop offset=".5" stop-color="#fff" stop-opacity=".22"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></linearGradient></defs></svg>
      <div class="sm-tonight">
        <div class="sm-side">${flag(h, "home")}<span>${ctx.esc(h.name)}</span></div>
        <div class="sm-kick"><small>${ctx.esc(when)}</small><b class="mono">${ctx.esc(ctx.when(start))}</b><em>${ctx.esc(ctx.t("versus"))}</em></div>
        <div class="sm-side">${flag(a, "away")}<span>${ctx.esc(a.name)}</span></div>
      </div>
      ${ctx.str(m.venue, 80) ? `<div class="wk-sub sm-venue wk-more">${ctx.icon("pin")} ${ctx.esc(ctx.str(m.venue, 80))}</div>` : ""}`;
  }

  const light = (c) => 0.2126 * parseInt(c.slice(0, 2), 16) + 0.7152 * parseInt(c.slice(2, 4), 16) + 0.0722 * parseInt(c.slice(4, 6), 16) > 170;
  const crest = (t, ctx) => `<span class="sm-crest${light(t.color) ? " light" : ""}" style="--team:#${t.color}">${ctx.esc(t.abbr)}</span>`;

  const day = (start, ctx) => {
    const s = ctx.stamp(start);
    if (s === null) return "";
    const d = new Date(s * 1000);
    const days = Math.round((new Date(d.toDateString()) - new Date(new Date().toDateString())) / 86400000);
    const label = days === 0 ? ctx.t("today_cap") : days === 1 ? ctx.t("tomorrow") : ctx.when(s, { weekday: "short", day: "numeric", month: "short" });
    return `${label} · ${ctx.when(s)}`;
  };

  const minuteOf = (m, ctx) => {
    const txt = ctx.pick(m, ["clock", "detail"], 40);
    if (/\b(ht|half ?time|intervallo|descanso|mi-temps)\b/i.test(txt)) return { pct: 50, ht: true };
    const n = txt.match(/(\d{1,3})(?:\s*\+\s*(\d{1,2}))?\s*'/) || txt.match(/^(\d{1,3})(?::\d{2})?$/);
    return n ? { pct: Math.min(100, (Number(n[1]) / 90) * 100), ht: false } : null;
  };

  const hockey = (() => {
    const CHIP = { live: ["live", true], goal: ["goal", true], overtime: ["ot", true], faceoff: ["faceoff", true], soon: ["soon", false],
      final: ["final", false], result: ["final", false], today: ["today", false], next: ["next", false] };
    const COLOR = /^[0-9a-f]{6}$/i;

    const team = (t, ctx) => {
      const o = t && typeof t === "object" ? t : {};
      const score = ctx.num(o.score);
      return { name: ctx.pick(o, ["short", "name", "abbr"], 40), abbr: (ctx.pick(o, ["abbr", "short", "name"], 12) || "?").slice(0, 3).toUpperCase(),
        color: COLOR.test(ctx.str(o.color, 6)) ? ctx.str(o.color, 6) : "38bdf8", score: score === null ? 0 : Math.max(0, Math.floor(score)),
        shots: ctx.num(o.shots ?? o.sog), record: ctx.str(o.record, 16) };
    };

    const crest = (t, ctx) => `<span class="hm-crest" style="--team:#${t.color}">${ctx.esc(t.abbr)}</span>`;

    function day(start, ctx) {
      const s = ctx.stamp(start);
      if (s === null) return "";
      const d = new Date(s * 1000);
      const days = Math.round((new Date(d.toDateString()) - new Date(new Date().toDateString())) / 86400000);
      const label = days === 0 ? ctx.t("today_cap") : days === 1 ? ctx.t("tomorrow") : ctx.when(s, { weekday: "short", day: "numeric", month: "short" });
      return `${label} · ${ctx.when(s)}`;
    }

    function periodOf(m, ctx) {
      const p = ctx.num(m.period);
      if (p !== null) return Math.max(0, Math.floor(p));
      const txt = ctx.pick(m, ["detail", "clock"], 40).toLowerCase();
      if (/\b(ot|overtime|so|shootout)\b/.test(txt)) return 4;
      const n = txt.match(/\b([1-3])(?:st|nd|rd|°|º|e|er)?\b/);
      return n ? Number(n[1]) : 0;
    }

    const tags = (g, ctx) => {
      const s = ctx.str(g.strength, 6).toUpperCase();
      return [g.powerplay === true || s === "PP" ? "PP" : "", g.shorthanded === true || s === "SH" ? "SH" : "", g.empty_net === true || s === "EN" ? "EN" : ""].filter(Boolean);
    };

    return {
      headline(d, ctx) {
        const data = d && typeof d === "object" ? d : {};
        const side = (x) => (x && typeof x === "object" ? { n: ctx.pick(x, ["short", "name", "abbr"], 20), s: ctx.num(x.score) } : { n: "", s: null });
        const home = side(data.home), away = side(data.away);
        if (!home.n || !away.n) return "";
        if (home.s === null || away.s === null) return { text: ctx.t("say_vs", { home: home.n, away: away.n }) };
        return { text: ctx.t("say_score", { home: home.n, hs: home.s, away: away.n, aws: away.s }) };
      },
      render(el, d, ctx) {
        const data = d && typeof d === "object" ? d : {};
        const m = data.match && typeof data.match === "object" ? data.match : {};
        const h = team(m.home, ctx), a = team(m.away, ctx);
        const state = ["pre", "in", "post"].includes(m.state) ? m.state : "pre";
        const [chipKey, live] = CHIP[data.kind] || (state === "in" ? CHIP.live : state === "post" ? CHIP.final : CHIP.next);
        const chip = chipKey === "live" ? ctx.tc("live") : ctx.t(`chip_${chipKey}`);
        if (!h.name && !a.name) { el.innerHTML = `${ctx.head({ icon: "timer", label: ctx.str(m.league_name, 30) || ctx.t("hockey") })}${ctx.empty(ctx.tc("waiting"))}`; return; }
        const played = state !== "pre";
        const per = periodOf(m, ctx);
        const status = state === "in" ? ctx.pick(m, ["detail", "clock"], 40) || ctx.t("period_in_progress") : state === "post" ? ctx.pick(m, ["detail"], 40) || ctx.t("hk_chip_final") : day(m.start, ctx);
        const goals = ctx.arr(m.events, 40).filter((e) => e && typeof e === "object" && e.kind === "goal").slice(-6);
        const win = state === "post" && h.score !== a.score ? (h.score > a.score ? "home" : "away") : "";
        const shots = h.shots !== null && a.shots !== null && h.shots + a.shots > 0 ? [h.shots, a.shots] : null;
        const highlight = ctx.str(data.highlight, 200);
        const until = state === "pre" ? ctx.stamp(m.start) : null;
        const segs = played ? [1, 2, 3, ...(per >= 4 ? [4] : [])].map((p) => `<i class="${state === "post" || p < per ? "done" : p === per ? "now" : ""}" title="${ctx.esc(p === 4 ? ctx.t("chip_ot") : ctx.t("period_n", { n: p }))}">${p === 4 ? "OT" : p}</i>`).join("") : "";
        el.innerHTML = `${ctx.head({ icon: "timer", label: ctx.str(m.league_name, 30) || ctx.t("hockey"), chip, live })}
          ${highlight ? `<div class="hm-flash">${ctx.esc(highlight)}</div>` : ""}
          <div class="hm-board">
            <div class="hm-team${win === "away" ? " lost" : ""}">${crest(h, ctx)}<span>${ctx.esc(h.name)}</span>${h.record ? `<small>${ctx.esc(h.record)}</small>` : ""}</div>
            <div class="hm-score"><div>${played ? `<b class="${win === "home" ? "win" : ""}">${h.score}</b><i>–</i><b class="${win === "away" ? "win" : ""}">${a.score}</b>` : `<i class="hm-vs">${ctx.esc(ctx.t("versus"))}</i>`}</div>
              <small>${ctx.esc(status)}</small>${until && until > ctx.now() ? `<small class="hm-until">${ctx.esc(ctx.ago(until))}</small>` : ""}</div>
            <div class="hm-team${win === "home" ? " lost" : ""}">${crest(a, ctx)}<span>${ctx.esc(a.name)}</span>${a.record ? `<small>${ctx.esc(a.record)}</small>` : ""}</div>
          </div>
          ${segs ? `<div class="hm-periods" aria-label="${ctx.esc(ctx.t("periods"))}">${segs}</div>` : ""}
          ${shots ? `<div class="hm-sog"><b class="mono">${ctx.esc(ctx.fmt(shots[0]))}</b><span class="hm-sogbar"><i style="width:${(shots[0] / (shots[0] + shots[1])) * 100}%"></i></span><b class="mono">${ctx.esc(ctx.fmt(shots[1]))}</b><small>${ctx.esc(ctx.t("shots"))}</small></div>` : ""}
          ${goals.length ? `<ul class="hm-goals">${goals.map((g) => {
            const side = g.side === "away" ? "away" : "home";
            const tg = tags(g, ctx);
            return `<li class="${side === "away" ? "r" : ""}"><i class="hm-puck"></i><b>${ctx.esc(ctx.str(g.player, 40) || (side === "away" ? a.abbr : h.abbr))}</b> <span>${ctx.esc(ctx.str(g.minute, 10))}</span>${tg.map((x) => `<em title="${ctx.esc(ctx.t(`tag_${x.toLowerCase()}`))}">${x}</em>`).join("")}</li>`;
          }).join("")}</ul>` : ""}
          ${!played && ctx.str(m.venue, 80) ? `<div class="wk-sub hm-venue">${ctx.icon("pin")} ${ctx.esc(ctx.str(m.venue, 80))}</div>` : ""}`;
      },
    };
  })();

  const isHockey = (d) => d && typeof d === "object" && (d.sport === "hockey" || (d.match && typeof d.match === "object" && d.match.sport === "hockey"));

  const impl = {
    render(el, raw, ctx) {
      if (isHockey(raw)) { hockey.render(el, raw, ctx); return; }
      const d = raw && typeof raw === "object" ? raw : {};
      const m = d.match && typeof d.match === "object" ? d.match : {};
      const h = team(m.home, ctx), a = team(m.away, ctx);
      const state = ["pre", "in", "post"].includes(m.state) ? m.state : "pre";
      const [chipKey, live] = CHIP[d.kind] || (state === "in" ? CHIP.live : state === "post" ? CHIP.final : CHIP.next);
      const chip = chipKey === "live" ? ctx.tc("live") : ctx.t(`chip_${chipKey}`);
      const league = ctx.str(m.league_name, 30) || ctx.t("football");
      if (!h.name && !a.name) { el.innerHTML = `${ctx.head({ icon: "star", label: league })}${ctx.empty(ctx.tc("waiting"))}`; return; }
      const kick = state === "pre" ? ctx.stamp(m.start) : null;
      if (kick !== null && kick - ctx.now() <= SOON && kick - ctx.now() > -900) { tonight(el, m, h, a, ctx); return; }
      const mine = ctx.str(d.team && typeof d.team === "object" ? d.team.id : d.team, 40);
      const side = mine && mine === h.id ? "home" : mine && mine === a.id ? "away" : "";
      const played = state !== "pre";
      const status = state === "in" ? ctx.pick(m, ["clock", "detail"], 40) || ctx.t("in_progress") : state === "post" ? ctx.pick(m, ["detail"], 40) || ctx.t("chip_final") : day(m.start, ctx);
      const events = ctx.arr(m.events, 40).filter((e) => e && typeof e === "object" && (e.kind === "goal" || e.kind === "red")).slice(-8);
      const win = state === "post" && h.score !== a.score ? (h.score > a.score ? "home" : "away") : "";
      const outcome = state === "post" && side ? (win === side ? "won" : win ? "lost" : "drew") : "";
      const highlight = ctx.str(d.highlight, 200);
      const until = state === "pre" ? ctx.stamp(m.start) : null;
      const clock = state === "in" ? minuteOf(m, ctx) : null;
      const last = d.last && typeof d.last === "object" && state === "pre" ? d.last : null;
      const lh = last ? team(last.home, ctx) : null, la = last ? team(last.away, ctx) : null;
      const box = el.closest(".widget");
      if (box) { box.classList.toggle("sm-goal", d.kind === "goal"); box.classList.toggle("sm-red", d.kind === "red"); }
      const teamCell = (t, s) => `<div class="sm-team${win && win !== s ? " lost" : ""}${side === s ? " mine" : ""}">${crest(t, ctx)}<span>${ctx.esc(t.name)}</span></div>`;
      el.innerHTML = `${ctx.head({ icon: "star", label: league, chip, live, state: d.kind === "red" ? "bad" : outcome === "won" ? "ok" : "" })}
        ${highlight ? `<div class="sm-flash${d.kind === "red" ? " red" : ""}">${ctx.icon(d.kind === "red" ? "alert" : "sparkle")}<span>${ctx.esc(highlight)}</span></div>` : ""}
        <div class="sm-board">
          ${teamCell(h, "home")}
          <div class="sm-score"><div>${played ? `<b class="${win === "home" ? "win" : ""}">${h.score}</b><i>–</i><b class="${win === "away" ? "win" : ""}">${a.score}</b>` : `<i class="sm-vs">${ctx.esc(ctx.t("versus"))}</i>`}</div>
            <small>${ctx.esc(status)}</small>${until && until > ctx.now() ? `<small class="sm-until">${ctx.esc(ctx.ago(until))}</small>` : ""}
            ${outcome ? `<em class="sm-out ${outcome}">${ctx.esc(ctx.t(`out_${outcome}`))}</em>` : ""}</div>
          ${teamCell(a, "away")}
        </div>
        ${clock ? `<div class="sm-clock${clock.ht ? " ht" : ""}"><i style="width:${clock.pct}%"></i><b></b></div>` : ""}
        ${events.length ? `<ul class="sm-goals">${events.map((g) => {
          const s = g.side === "away" ? "away" : "home";
          const tag = [g.penalty ? ctx.t("penalty") : "", g.own_goal ? ctx.t("own_goal") : ""].filter(Boolean).join(" ");
          return `<li class="${s === "away" ? "r" : ""}${g.kind === "red" ? " card" : ""}"><i class="${g.kind === "red" ? "sm-card" : "sm-ball"}"></i><b>${ctx.esc(ctx.str(g.player, 40) || (s === "away" ? a.abbr : h.abbr))}</b> <span>${ctx.esc(ctx.str(g.minute, 10))}${tag ? ` ${ctx.esc(tag)}` : ""}</span></li>`;
        }).join("")}</ul>` : ""}
        ${!played && ctx.str(m.venue, 80) ? `<div class="wk-sub sm-venue">${ctx.icon("pin")} ${ctx.esc(ctx.str(m.venue, 80))}</div>` : ""}
        ${lh && la && (lh.name || la.name) ? `<div class="sm-last"><small>${ctx.esc(ctx.t("last"))}</small><span>${ctx.esc(lh.abbr)} <b class="mono">${lh.score}–${la.score}</b> ${ctx.esc(la.abbr)}</span></div>` : ""}`;
    },
    destroy(el) { el.closest(".widget")?.classList.remove("sm-goal", "sm-red"); },
  };
  impl.headline = (d, ctx) => {
    if (isHockey(d)) return hockey.headline(d, ctx);
    const data = d && typeof d === "object" ? d : {};
    const side = (x) => (x && typeof x === "object" ? { n: ctx.pick(x, ["short", "name", "abbr"], 20), s: ctx.num(x.score) } : { n: "", s: null });
    const home = side(data.home), away = side(data.away);
    if (!home.n || !away.n) return "";
    if (home.s === null || away.s === null) return { text: ctx.t("say_vs", { home: home.n, away: away.n }) };
    return { text: ctx.t("say_score", { home: home.n, hs: home.s, away: away.n, aws: away.s }) };
  };
  NuxivaDesk.register("sport_match", impl);
})();
