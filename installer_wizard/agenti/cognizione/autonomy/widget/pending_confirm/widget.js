(() => {
  const obj = (v) => (v && typeof v === "object" ? v : {});
  const KINDS = new Set(["plan", "tool"]);
  const ID = /^[A-Za-z0-9_-]{1,64}$/;
  const post = (url, body) => fetch(url, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body || {}) }).then((r) => r.ok).catch(() => false);
  const decide = (item, yes) => (item.kind === "tool"
    ? post(`/api/mcp/consents/${encodeURIComponent(item.id)}/${yes ? "approve" : "deny"}`)
    : post(`/api/autonomy/approvals/${encodeURIComponent(item.id)}`, { approve: yes }));

  function rows(d, ctx) {
    return ctx.arr(obj(d).items, 6).map(obj).map((x) => ({ kind: KINDS.has(x.kind) ? x.kind : "", id: ctx.str(x.id, 64), title: ctx.str(x.title, 100),
      text: ctx.str(x.text, 300), at: ctx.stamp(x.at), left: ctx.num(x.expires_in) })).filter((x) => x.kind && ID.test(x.id) && x.title);
  }

  NuxivaDesk.register("pending_confirm", {
    headline(d, ctx) {
      const n = rows(d, ctx).length;
      return n ? { text: ctx.count("say_some", n), tone: "warn" } : "";
    },
    render(el, d, ctx) {
      const list = rows(d, ctx);
      const head = ctx.head({ icon: "check", label: ctx.t("label"), chip: list.length ? ctx.count("count", list.length) : "", live: list.length > 0, state: list.length ? "warn" : "" });
      if (!list.length) { el.innerHTML = `${head}${ctx.empty(ctx.t("none"))}`; return; }
      el.innerHTML = `${head}<ul class="pc-list" role="list">${list.map((x, i) => `<li class="pc-item" data-i="${i}" style="--i:${i}">
          <span class="pc-ic">${ctx.icon(x.kind === "tool" ? "key" : "brain")}</span>
          <span class="pc-txt"><b>${ctx.esc(x.title)}</b>${x.text ? `<small class="wk-more">${ctx.esc(x.text)}</small>` : ""}
            <em>${ctx.esc([ctx.t(`k_${x.kind}`), x.left !== null ? ctx.t("left", { n: Math.max(0, Math.round(x.left)) }) : x.at ? ctx.ago(x.at) : ""].filter(Boolean).join(" · "))}</em></span>
          <span class="pc-act"><button type="button" class="wk-btn primary" data-a="yes">${ctx.esc(ctx.t("yes"))}</button><button type="button" class="wk-btn" data-a="no">${ctx.esc(ctx.t("no"))}</button></span>
        </li>`).join("")}</ul>`;
      el.onclick = (e) => {
        const b = e.target.closest("[data-a]");
        const card = b && b.closest("[data-i]");
        const item = card && list[Number(card.dataset.i)];
        if (!item) return;
        e.stopPropagation();
        card.querySelectorAll("button").forEach((x) => { x.disabled = true; });
        decide(item, b.dataset.a === "yes").then((ok) => {
          if (ok) { card.classList.add("gone"); setTimeout(() => card.remove(), 400); }
          else card.querySelectorAll("button").forEach((x) => { x.disabled = false; });
        });
      };
    },
  });
})();
