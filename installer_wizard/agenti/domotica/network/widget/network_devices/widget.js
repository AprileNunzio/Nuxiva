(() => {
  const ICON = { router: "network", ap: "wifi", phone: "phone", computer: "cpu", server: "server", printer: "printer", tv: "video", camera: "camera", nas: "memory", iot: "bolt", esp: "chip", raspberry: "chip", speaker: "music", homeassistant: "home", console: "play", nuxiva: "brain", unknown: "lan" };
  const ORDER = Object.keys(ICON);
  const MAX = 12;
  const clean = (s) => s.replace(/^[^\p{L}\p{N}]+/u, "").trim();

  function rows(d, ctx) {
    const src = Array.isArray(d.devices) ? d.devices : d.items;
    return ctx.arr(src, 60).filter((x) => x && typeof x === "object").map((x) => {
      const type = Object.hasOwn(ICON, x.type) ? x.type : "unknown";
      return { label: clean(ctx.pick(x, ["label", "name", "hostname"], 60)), ip: ctx.pick(x, ["value", "ip"], 45), type,
        online: x.online !== false, trusted: x.trusted === true, room: ctx.str(x.room, 40), since: ctx.stamp(x.since ?? x.first_seen) };
    }).filter((x) => x.label || x.ip);
  }

  const single = (() => {
    const IPV4 = /^(?:(?:25[0-5]|2[0-4]\d|1?\d?\d)\.){3}(?:25[0-5]|2[0-4]\d|1?\d?\d)$/;
    const MAC = /^[0-9a-f]{2}([:-])(?:[0-9a-f]{2}\1){4}[0-9a-f]{2}$/i;
    const KIND = [
      [/iphone|android|pixel|galaxy|xiaomi|redmi|oneplus|huawei|oppo|phone|mobile/i, "phone", "k_phone"],
      [/printer|epson|canon|brother|hp ?inc|laserjet|stampante/i, "printer", "k_printer"],
      [/cam|hikvision|dahua|reolink|ezviz|ring|arlo|axis/i, "camera", "k_camera"],
      [/tv|chromecast|roku|fire ?stick|sonos|lg ?elec|bravia|apple ?tv|shield/i, "video", "k_media"],
      [/raspberry|server|nas|synology|qnap|proxmox|ubuntu|debian|truenas/i, "server", "k_server"],
      [/router|gateway|fritz|tp-?link|ubiquiti|unifi|mikrotik|netgear|asus ?rt|zyxel|switch|access ?point/i, "network", "k_network"],
      [/espressif|esp32|esp8266|tuya|shelly|sonoff|tasmota|zigbee|hue|nest|tado|meross|iot/i, "chip", "k_iot"],
      [/macbook|imac|laptop|desktop|pc|thinkpad|dell|lenovo|intel|surface|windows/i, "cpu", "k_computer"],
    ];

    function kindOf(text) { return KIND.find(([re]) => re.test(text)) || [null, "lan", "k_unknown"]; }
    const randomMac = (mac) => MAC.test(mac) && (parseInt(mac.slice(0, 2), 16) & 2) === 2;

    return {
      headline(d, ctx) {
        const data = d && typeof d === "object" ? d : {};
        return data.known === true || data.trusted === true ? { text: ctx.t("say_known"), tone: "ok" } : { text: ctx.t("say_new"), tone: "warn" };
      },
      render(el, d, ctx) {
        const data = d && typeof d === "object" ? d : {};
        const ip = ctx.str(data.ip, 45), mac = ctx.str(data.mac, 17).toLowerCase();
        const host = ctx.pick(data, ["hostname", "name"], 60), vendor = ctx.str(data.vendor, 60);
        const ipOk = IPV4.test(ip) || (ip.includes(":") && /^[0-9a-f:]{2,45}$/i.test(ip));
        const macOk = MAC.test(mac);
        const [, ic, kk] = kindOf(`${host} ${vendor} ${ctx.str(data.type, 30)}`);
        const seen = ctx.stamp(data.first_seen ?? data.seen ?? data.at);
        const known = data.known === true || data.trusted === true;
        const ports = ctx.arr(data.ports, 12).map((p) => ctx.num(typeof p === "object" && p ? p.port : p)).filter((p) => Number.isInteger(p) && p > 0 && p < 65536);
        if (!ipOk && !macOk && !host) { el.innerHTML = `${ctx.head({ icon: "lan", label: ctx.t("ld_label") })}${ctx.empty(ctx.tc("waiting"))}`; return; }
        const priv = randomMac(mac);
        el.innerHTML = `${ctx.head({ icon: "lan", label: ctx.t("ld_label"), chip: ctx.t(known ? "chip_known" : "chip"), live: !known, state: known ? "" : "warn" })}
          <div class="ld-hero"><span class="ld-ic${known ? "" : " new"}">${ctx.icon(ic)}</span>
            <span class="ld-main"><span class="wk-title">${ctx.esc(host || vendor || ip || mac)}</span><span class="wk-sub">${ctx.esc([ctx.t(kk), seen ? ctx.ago(seen) : ""].filter(Boolean).join(" · "))}</span></span></div>
          <dl class="wk-kv ld-kv">
            <dt>IP</dt><dd class="mono">${ipOk ? ctx.esc(ip) : "—"}</dd>
            <dt>MAC</dt><dd class="mono wk-faint">${macOk ? ctx.esc(mac) : "—"}${priv ? ` <span class="ld-tag" title="${ctx.esc(ctx.t("random_mac_hint"))}">${ctx.esc(ctx.t("random_mac"))}</span>` : ""}</dd>
            <dt>${ctx.esc(ctx.t("vendor"))}</dt><dd>${ctx.esc(vendor || (priv ? ctx.t("vendor_hidden") : "—"))}</dd>
            ${ports.length ? `<dt>${ctx.esc(ctx.t("ports"))}</dt><dd class="mono ld-ports">${ports.map((p) => `<span>${p}</span>`).join("")}</dd>` : ""}
          </dl>
          ${known ? "" : `<div class="ld-hint">${ctx.icon("shield")}<span>${ctx.esc(ctx.t("hint"))}</span></div>`}`;
      },
    };
  })();

  const topology = (() => {
    const ICON = { router: "network", ap: "wifi", phone: "phone", computer: "cpu", server: "server", printer: "printer", tv: "video", camera: "camera", nas: "memory", iot: "bolt", esp: "chip", raspberry: "chip", speaker: "music", homeassistant: "home", console: "play", nuxiva: "brain", unknown: "lan" };
    const IPV4 = /\b(?:(?:25[0-5]|2[0-4]\d|1?\d?\d)\.){3}(?:25[0-5]|2[0-4]\d|1?\d?\d)\b/;
    const W = 420, H = 270, CX = W / 2, CY = H / 2, MAX = 24;

    function nodes(d, ctx) {
      const src = d.devices ?? d.nodes ?? d.items;
      if (Array.isArray(src)) {
        return ctx.arr(src, 80).filter((x) => x && typeof x === "object").map((x) => ({
          label: ctx.pick(x, ["label", "name", "hostname"], 40).replace(/^[^\p{L}\p{N}]+/u, ""), ip: ctx.pick(x, ["ip", "value"], 45),
          type: Object.hasOwn(ICON, x.type) ? x.type : "unknown", online: x.online !== false, trusted: x.trusted === true,
        })).filter((x) => x.label || x.ip);
      }
      return ctx.lines(d.content, 40, 6000).map((line) => {
        const ip = (line.match(IPV4) || [""])[0];
        const label = line.replace(IPV4, "").replace(/[()[\]\-–—:|,]+/g, " ").replace(/\s+/g, " ").trim().slice(0, 40);
        const low = line.toLowerCase();
        const type = /router|gateway|fritz/.test(low) ? "router" : /nuxiva/.test(low) ? "nuxiva" : /phone|iphone|android|telefono/.test(low) ? "phone" : /printer|stampante/.test(low) ? "printer" : /tv|chromecast/.test(low) ? "tv" : /cam/.test(low) ? "camera" : /nas/.test(low) ? "nas" : /server|raspberry/.test(low) ? "server" : /pc|laptop|computer|macbook/.test(low) ? "computer" : "unknown";
        return { label, ip, type, online: !/offline|spento|down/.test(low), trusted: false };
      }).filter((x) => x.ip);
    }

    const short = (s, n = 12) => (Array.from(s).length > n ? `${Array.from(s).slice(0, n - 1).join("")}…` : s);
    const glyph = (ctx, name, x, y, size) => ctx.icon(name).replace("<svg ", `<svg x="${(x - size / 2).toFixed(1)}" y="${(y - size / 2).toFixed(1)}" width="${size}" height="${size}" `);

    return {
      headline(d, ctx) {
        const data = d && typeof d === "object" ? d : {};
        const list = ctx.arr(data.devices ?? data.nodes ?? data.items, 200).filter((x) => x && typeof x === "object");
        if (!list.length) return "";
        const odd = list.filter((x) => x.trusted === false).length;
        return odd ? { text: ctx.count("say_odd", odd), tone: "warn" } : { text: ctx.count("say_ok", list.length), tone: "ok" };
      },
      render(el, d, ctx) {
        const data = d && typeof d === "object" ? d : {};
        const all = nodes(data, ctx);
        const gwIp = ctx.str(data.gateway, 45);
        let hub = all.find((x) => x.type === "router") || all.find((x) => gwIp && x.ip === gwIp);
        const subnet = ctx.str(data.subnet, 45);
        if (!all.length) { el.innerHTML = ""; return; }
        if (!hub) hub = { label: ctx.t("gateway"), ip: gwIp, type: "router", online: true, virtual: true };
        const ring = all.filter((x) => x !== hub).sort((a, b) => (b.online - a.online) || a.type.localeCompare(b.type)).slice(0, MAX);
        const outer = ring.length > 12;
        const pos = ring.map((x, i) => {
          const inner = !outer || i % 2 === 0;
          const n = outer ? Math.ceil(ring.length / 2) : ring.length;
          const k = outer ? Math.floor(i / 2) : i;
          const a = -Math.PI / 2 + (k / n) * Math.PI * 2 + (outer && !inner ? Math.PI / n : 0);
          const rx = inner ? (outer ? 120 : 160) : 180, ry = inner ? (outer ? 70 : 96) : 112;
          return { x: CX + Math.cos(a) * rx, y: CY + Math.sin(a) * ry };
        });
        const links = ring.map((x, i) => `<line class="nt-link${x.online ? "" : " off"}" x1="${CX}" y1="${CY}" x2="${pos[i].x.toFixed(1)}" y2="${pos[i].y.toFixed(1)}" style="--d:${(1.4 + (i % 5) * 0.25).toFixed(2)}s"/>`).join("");
        const dots = ring.map((x, i) => `<g class="nt-node${x.online ? "" : " off"}${x.type === "nuxiva" ? " me" : ""}${!x.trusted && data.trusted_known ? " warn" : ""}" data-i="${i}" tabindex="0" role="button" aria-label="${ctx.esc(`${x.label || x.ip} ${x.ip}`)}">
            <circle cx="${pos[i].x.toFixed(1)}" cy="${pos[i].y.toFixed(1)}" r="13"/>${glyph(ctx, ICON[x.type], pos[i].x, pos[i].y, 13)}
            <text x="${pos[i].x.toFixed(1)}" y="${(pos[i].y + 25).toFixed(1)}">${ctx.esc(short(x.label || x.ip))}</text><title>${ctx.esc(`${x.label}\n${x.ip}\n${ctx.t(`t_${x.type}`)}`)}</title></g>`).join("");
        el.innerHTML = `${subnet ? `<div class="wk-faint nt-subnet mono">${ctx.esc(subnet)}</div>` : ""}
          <div class="nt-wrap"><svg class="nt-map" viewBox="0 0 ${W} ${H}" role="img" aria-label="${ctx.esc(ctx.t("title"))}">
            <defs><radialGradient id="nt-glow-${el.dataset.ntId || (el.dataset.ntId = Math.random().toString(36).slice(2, 8))}"><stop offset="0" stop-color="currentColor" stop-opacity=".35"/><stop offset="1" stop-color="currentColor" stop-opacity="0"/></radialGradient></defs>
            <circle class="nt-halo" cx="${CX}" cy="${CY}" r="46" fill="url(#nt-glow-${el.dataset.ntId})"/>
            ${links}${dots}
            <g class="nt-hub"><circle cx="${CX}" cy="${CY}" r="20"/>${glyph(ctx, "network", CX, CY, 18)}<text x="${CX}" y="${CY + 34}">${ctx.esc(short(hub.label || ctx.t("gateway"), 16))}</text></g>
          </svg></div>
          <div class="nt-info" aria-live="polite">${ctx.esc(hub.ip ? `${ctx.t("gateway")} · ${hub.ip}` : "")}${all.length - 1 > MAX ? ` · ${ctx.esc(ctx.t("nt_more", { n: all.length - 1 - MAX }))}` : ""}</div>`;
        const info = el.querySelector(".nt-info");
        const show = (g) => {
          el.querySelectorAll(".nt-node.sel").forEach((n) => n.classList.remove("sel"));
          const x = ring[Number(g.dataset.i)];
          if (!x) return;
          g.classList.add("sel");
          info.textContent = [x.label, x.ip, ctx.t(`t_${x.type}`), ctx.t(x.online ? "online_word" : "offline_word")].filter(Boolean).join(" · ");
        };
        el.querySelectorAll(".nt-node").forEach((g) => {
          g.addEventListener("click", (e) => { e.stopPropagation(); show(g); });
          g.addEventListener("keydown", (e) => { if (e.key === "Enter" || e.key === " ") { e.preventDefault(); show(g); } });
        });
      },
    };
  })();

  const isSingle = (d) => d && typeof d === "object" && !Array.isArray(d.devices) && !Array.isArray(d.items) && !Array.isArray(d.nodes) && (typeof d.ip === "string" || typeof d.mac === "string");

  NuxivaDesk.register("network_devices", {
    headline(d, ctx) {
      if (isSingle(d)) return single.headline(d, ctx);
      const data = d && typeof d === "object" ? d : {};
      const list = ctx.arr(data.devices ?? data.nodes ?? data.items, 200).filter((x) => x && typeof x === "object");
      if (!list.length) return "";
      const odd = list.filter((x) => x.trusted === false).length;
      return odd ? { text: ctx.count("say_odd", odd), tone: "warn" } : { text: ctx.count("say_ok", list.length), tone: "ok" };
    },
    render(el, d, ctx) {
      if (isSingle(d)) { single.render(el, d, ctx); return; }
      const data = d && typeof d === "object" ? d : {};
      const list = rows(data, ctx);
      const online = list.filter((x) => x.online);
      const head = ctx.head({ icon: "network", label: ctx.t("label"), chip: list.length ? ctx.count("connected", online.length) : "", live: online.length > 0 });
      if (!list.length) { el.innerHTML = `${head}${ctx.empty(ctx.t("none"))}`; return; }
      const known = list.some((x) => x.trusted);
      const types = new Map();
      for (const x of online) types.set(x.type, (types.get(x.type) || 0) + 1);
      const sorted = [...list].sort((a, b) => (b.online - a.online) || (known ? a.trusted - b.trusted : 0) || ORDER.indexOf(a.type) - ORDER.indexOf(b.type) || a.label.localeCompare(b.label));
      const shown = sorted.slice(0, MAX);
      const now = ctx.now();
      el.innerHTML = `${head}
        ${types.size > 1 ? `<div class="nd-types">${[...types].sort((a, b) => b[1] - a[1]).slice(0, 6).map(([t, n]) => `<span title="${ctx.esc(ctx.t(`t_${t}`))}">${ctx.icon(ICON[t])}<b class="mono">${n}</b></span>`).join("")}</div>` : ""}
        <ul class="nd-list">${shown.map((x, i) => {
          const fresh = x.since && now - x.since < 86400;
          const flag = known && !x.trusted && x.online;
          return `<li class="nd-row${x.online ? "" : " off"}${flag ? " warn" : ""}" style="--i:${i}"><span class="nd-ic">${ctx.icon(ICON[x.type])}<i class="nd-dot" aria-hidden="true"></i></span>
            <span class="nd-txt"><b title="${ctx.esc(x.label)}">${ctx.esc(x.label || x.ip)}</b><small>${ctx.esc([ctx.t(`t_${x.type}`), x.room].filter(Boolean).join(" · "))}</small></span>
            <span class="nd-end">${fresh ? `<em class="nd-new">${ctx.esc(ctx.t("new"))}</em>` : ""}${flag ? `<em class="nd-unk" title="${ctx.esc(ctx.t("untrusted_hint"))}">${ctx.esc(ctx.t("untrusted"))}</em>` : ""}<span class="mono nd-ip">${ctx.esc(x.ip)}</span></span></li>`;
        }).join("")}</ul>
        ${list.length > MAX ? `<div class="wk-faint nd-more">${ctx.esc(ctx.t("more", { n: list.length - MAX }))}</div>` : ""}
        ${list.length >= 3 ? '<div class="wk-more nd-map"></div>' : ""}`;
      const map = el.querySelector(".nd-map");
      if (map) topology.render(map, data, ctx);
    },
  });
})();
