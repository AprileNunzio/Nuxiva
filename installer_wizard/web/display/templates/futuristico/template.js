(() => {
  const ID = "futuristico";
  const KEY = "nuxiva.display.focus";
  const CHOICES = Object.freeze(["auto", "lavoro", "casa", "salute", "off"]);
  const DOMAINS = Object.freeze([
    ["salute", /health|salute|sleep|sonno|heart|battito|step|passi|water_intake|hydrat|medic|pill|fitness|workout|mood|wellness|calorie|weight|peso/],
    ["lavoro", /kanban|ssh|agenda|calendar|mail|inbox|project|task|todo|git|build|deploy|meeting|work|focus|sprint|ticket|token_usage|brain|network_devices|backup|server|calculator|clipboard|news|document/],
    ["casa", /light|luci|clima|climate|thermo|temperat|camera|energy|energia|door|porta|window|finestra|plant|pianta|robot|vacuum|shutter|tende|curtain|bell|campanello|garage|home|casa|room|stanza|appliance|lavatrice|air|aria|solar|weather|meteo|map|timer|music|musica|presence|people|persone|lock|alarm|smoke|gas/],
  ]);
  const LABELS = Object.freeze({ lavoro: "Lavoro", casa: "Casa", salute: "Salute" });
  let tag = null, select = null, observer = null, tick = 0, scheduled = 0, onStorage = null, onChange = null;

  const choice = () => {
    const q = new URLSearchParams(location.search).get("focus");
    if (CHOICES.includes(q)) { try { localStorage.setItem(KEY, q); } catch (err) {} return q; }
    try { const v = localStorage.getItem(KEY); return CHOICES.includes(v) ? v : "auto"; } catch (err) { return "auto"; }
  };
  const byClock = (d = new Date()) => {
    const m = d.getHours() * 60 + d.getMinutes(), weekday = d.getDay() > 0 && d.getDay() < 6;
    if (m >= 360 && m < 510) return "salute";
    if (weekday && m >= 510 && m < 1110) return "lavoro";
    return "casa";
  };
  const resolve = () => {
    const c = choice();
    return c === "auto" ? byClock() : c === "off" ? "" : c;
  };
  const domainOf = (el) => {
    const m = /(?:^|\s)w-([a-z0-9_]+)/.exec(el.className);
    if (!m) return "";
    for (const [name, re] of DOMAINS) if (re.test(m[1])) return name;
    return "";
  };
  const protectedCard = (el) => ["urgent", "essential", "priority-overlay", "takeover", "fullscreen"].some((c) => el.classList.contains(c));
  const paint = () => {
    scheduled = 0;
    const focus = resolve(), desk = document.getElementById("desk");
    if (focus) document.body.dataset.focus = focus; else delete document.body.dataset.focus;
    if (tag) tag.innerHTML = focus ? `<b>${LABELS[focus]}</b> · in primo piano` : "";
    if (!desk) return;
    for (const el of desk.children) {
      if (!el.classList.contains("widget")) continue;
      const dom = domainOf(el);
      let state = "";
      if (focus && !protectedCard(el)) state = dom === focus ? "focus" : dom ? "bg" : "";
      if (state) el.dataset.ctx = state; else delete el.dataset.ctx;
    }
  };
  const schedule = () => { if (!scheduled) scheduled = requestAnimationFrame(paint); };
  const set = (value) => {
    const next = CHOICES.includes(value) ? value : "auto";
    try { localStorage.setItem(KEY, next); } catch (err) {}
    schedule();
    return next;
  };

  const mount = () => {
    tag = document.createElement("div");
    tag.className = "ctx-tag";
    tag.setAttribute("aria-hidden", "true");
    document.body.appendChild(tag);
    select = document.getElementById("focus-pref");
    if (select) {
      select.value = choice();
      onChange = (e) => { set(e.target.value); e.target.value = choice(); };
      select.addEventListener("change", onChange);
    }
    const desk = document.getElementById("desk");
    if (desk) { observer = new MutationObserver(schedule); observer.observe(desk, { childList: true }); }
    tick = setInterval(() => { if (!document.hidden) schedule(); }, 60000);
    onStorage = (e) => { if (e.key === KEY) schedule(); };
    window.addEventListener("storage", onStorage);
    schedule();
  };
  const unmount = () => {
    if (scheduled) cancelAnimationFrame(scheduled);
    scheduled = 0;
    clearInterval(tick);
    if (observer) observer.disconnect();
    if (select && onChange) select.removeEventListener("change", onChange);
    if (onStorage) window.removeEventListener("storage", onStorage);
    if (tag) tag.remove();
    delete document.body.dataset.focus;
    document.querySelectorAll("#desk > .widget[data-ctx]").forEach((el) => { delete el.dataset.ctx; });
    tag = select = observer = onStorage = onChange = null;
  };

  window.NuxivaTemplates.register(ID, { mount, unmount, focus: Object.freeze({ get: choice, set, resolve, choices: CHOICES }) });
})();
