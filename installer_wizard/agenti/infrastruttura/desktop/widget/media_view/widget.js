(() => {
  const BLOB = /^\/api\/media\/blob\/[A-Za-z0-9_-]{22,64}$/;
  const ROTATE = 9000;
  const src = (v) => (typeof v === "string" && BLOB.test(v) ? v : "");
  const dim = (n) => { const x = Number(n); return Number.isFinite(x) && x > 0 && x < 20000 ? Math.round(x) : 0; };
  const initial = (s) => (Array.from(String(s).replace(/["'<>]/g, "").trim())[0] || "?").toUpperCase();

  function picture(pic, ctx, alt, cls) {
    const s = src(pic && pic.src);
    if (!s) return "";
    const w = dim(pic.w), h = dim(pic.h);
    return `<img class="${cls}" src="${ctx.esc(s)}" alt="${ctx.esc(alt)}" decoding="async" referrerpolicy="no-referrer"${w && h ? ` width="${w}" height="${h}"` : ""}>`;
  }

  const size = (pic) => (dim(pic && pic.w) && dim(pic && pic.h) ? `${dim(pic.w)} × ${dim(pic.h)}` : "");
  const meta = (parts, ctx) => {
    const list = parts.filter(Boolean);
    return list.length ? `<div class="mv-meta">${list.map((p) => `<span>${ctx.esc(p)}</span>`).join("")}</div>` : "";
  };

  function image(d, ctx) {
    const caption = ctx.str(d.caption, 240);
    return `<figure class="mv-figure">${picture(d, ctx, caption || ctx.t("image"), "mv-img")}
      <figcaption>${caption.length > 120 ? `<span class="mv-cap">${ctx.esc(caption)}</span>` : ""}${meta([size(d)], ctx)}</figcaption></figure>`;
  }

  function gallery(d, ctx) {
    const items = ctx.arr(d.items, 12).filter((i) => i && typeof i === "object" && src(i.src));
    if (!items.length) return ctx.empty(ctx.t("nothing"));
    const caption = ctx.str(d.caption, 240), skipped = Math.max(0, Number(d.skipped) || 0);
    return `<figure class="mv-figure mv-gallery" data-n="${items.length}">
        <div class="mv-stage">${items.map((p, i) => picture(p, ctx, caption || ctx.t("photo_n", { n: i + 1 }), `mv-img${i ? "" : " on"}`)).join("")}</div>
        <figcaption>${caption.length > 120 ? `<span class="mv-cap">${ctx.esc(caption)}</span>` : ""}${meta([ctx.count("photos", items.length), skipped ? ctx.count("skipped", skipped) : ""], ctx)}</figcaption>
        ${items.length > 1 ? `<div class="mv-thumbs" role="tablist">${items.map((p, i) => `<button type="button" class="mv-thumb${i ? "" : " on"}" data-i="${i}" role="tab" aria-selected="${i ? "false" : "true"}" aria-label="${ctx.esc(ctx.t("photo_n", { n: i + 1 }))}">${picture(p, ctx, "", "")}</button>`).join("")}</div>` : ""}
      </figure>`;
  }

  function prose(blocks, ctx) {
    return blocks.map((b) => (b.h ? `<h4>${ctx.esc(ctx.str(b.text, 600))}</h4>` : `<p>${ctx.esc(ctx.str(b.text, 600))}</p>`)).join("");
  }

  function web(d, ctx) {
    const blocks = ctx.arr(d.blocks, 40).filter((b) => b && typeof b === "object" && ctx.str(b.text, 600));
    const title = ctx.str(d.title, 200), lead = ctx.str(d.description, 400);
    const words = Math.max(0, Number(d.words) || 0), minutes = words ? Math.max(1, Math.round(words / 220)) : 0;
    const published = ctx.str(d.published, 40);
    return `${d.image ? `<div class="mv-cover">${picture(d.image, ctx, title, "mv-img")}</div>` : ""}
      ${meta([ctx.str(d.site, 80) !== ctx.str(d.source, 120) ? ctx.str(d.site, 80) : "", published ? ctx.when(published, { day: "numeric", month: "short", year: "numeric" }) : "",
        ctx.str(d.author, 80), minutes ? ctx.count("minutes", minutes) : ""], ctx)}
      ${title.length > 120 ? `<div class="wk-title mv-title">${ctx.esc(title)}</div>` : ""}
      ${lead ? `<p class="mv-lead">${ctx.esc(lead)}</p>` : ""}
      ${blocks.length ? `<div class="mv-read" tabindex="0">${prose(blocks, ctx)}</div>` : (!lead ? ctx.empty(ctx.t("no_text")) : "")}`;
  }

  function mail(d, ctx) {
    const from = ctx.str(d.from, 160), subject = ctx.str(d.subject, 240), text = ctx.str(d.body, 6000);
    const attachments = ctx.arr(d.attachments, 12).map((a) => ctx.str(a, 120)).filter(Boolean);
    const paras = text.split(/\n{2,}/).map((p) => p.trim()).filter(Boolean);
    return `<div class="mv-from"><span class="mv-avatar" aria-hidden="true">${ctx.esc(initial(from))}</span>
        <span class="mv-who"><b>${ctx.esc(from || ctx.t("unknown_sender"))}</b>${meta([d.when ? ctx.when(d.when, { weekday: "short", day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" }) : "", ctx.str(d.account, 120)], ctx)}</span></div>
      ${subject.length > 120 ? `<div class="wk-title mv-title">${ctx.esc(subject)}</div>` : ""}
      ${paras.length ? `<div class="mv-read mv-mail" tabindex="0">${paras.map((p) => `<p>${ctx.esc(p)}</p>`).join("")}</div>` : ctx.empty(ctx.t("no_text"))}
      ${attachments.length ? `<ul class="mv-att">${attachments.map((a) => `<li>${ctx.icon("file")}<span>${ctx.esc(a)}</span></li>`).join("")}</ul>` : ""}`;
  }

  function feed(d, ctx) {
    const items = ctx.arr(d.items, 8).filter((i) => i && typeof i === "object" && ctx.str(i.title, 200));
    if (!items.length) return ctx.empty(ctx.t("nothing"));
    return `<ul class="mv-feed">${items.map((i) => {
      const when = i.published ? ctx.when(i.published, { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" }) : "";
      return `<li class="mv-item">${i.image ? picture(i.image, ctx, "", "mv-thumb-img") : ""}
        <span class="mv-itext"><b>${ctx.esc(ctx.str(i.title, 200))}</b>${ctx.str(i.summary, 320) ? `<small>${ctx.esc(ctx.str(i.summary, 320))}</small>` : ""}${meta([ctx.str(i.host, 120), when], ctx)}</span></li>`;
    }).join("")}</ul>`;
  }

  const VIEWS = { image, gallery, web, mail, feed };

  function stop(el) {
    clearInterval(el._mvT);
    el._mvT = 0;
    if (el._mvRO) { el._mvRO.disconnect(); el._mvRO = null; }
  }

  function pick(el, i) {
    const imgs = el.querySelectorAll(".mv-stage > .mv-img"), thumbs = el.querySelectorAll(".mv-thumb");
    if (!imgs.length) return;
    const n = ((i % imgs.length) + imgs.length) % imgs.length;
    imgs.forEach((img, k) => img.classList.toggle("on", k === n));
    thumbs.forEach((t, k) => { t.classList.toggle("on", k === n); t.setAttribute("aria-selected", k === n ? "true" : "false"); });
    el._mvI = n;
  }

  function fade(read) {
    const over = read.scrollHeight > read.clientHeight + 4;
    read.classList.toggle("over", over && read.scrollTop < read.scrollHeight - read.clientHeight - 4);
  }

  function wire(el) {
    el.querySelectorAll(".mv-read").forEach((read) => {
      requestAnimationFrame(() => fade(read));
      read.addEventListener("scroll", () => fade(read), { passive: true });
      if (window.ResizeObserver) {
        el._mvRO = el._mvRO || new ResizeObserver((entries) => entries.forEach((e) => fade(e.target)));
        el._mvRO.observe(read);
      }
    });
    const thumbs = el.querySelector(".mv-thumbs");
    if (!thumbs) return;
    el._mvI = 0;
    thumbs.addEventListener("click", (e) => {
      const b = e.target.closest(".mv-thumb");
      if (!b) return;
      stop(el);
      pick(el, Number(b.dataset.i) || 0);
    });
    if (!window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
      el._mvT = setInterval(() => { if (!document.hidden) pick(el, (el._mvI || 0) + 1); }, ROTATE);
    }
  }

  function render(el, d, ctx) {
    stop(el);
    const data = d && typeof d === "object" ? d : {};
    const view = VIEWS[data.kind];
    el.innerHTML = view ? `<div class="mv mv-${data.kind}">${view(data, ctx)}</div>` : ctx.empty(ctx.t("nothing"));
    wire(el);
  }

  NuxivaDesk.register("media_view", {
    headline(d, ctx) {
      const data = d && typeof d === "object" ? d : {};
      if (data.kind === "image") return ctx.str(data.caption, 120) || ctx.t("say_image");
      if (data.kind === "gallery") return ctx.str(data.caption, 120) || ctx.count("say_photos", ctx.arr(data.items, 12).length);
      if (data.kind === "web") return ctx.str(data.title, 120) || ctx.t("say_page");
      if (data.kind === "mail") return ctx.str(data.subject, 120) || ctx.t("say_mail");
      if (data.kind === "feed") return ctx.str(data.title, 120) || ctx.count("say_news", ctx.arr(data.items, 8).length);
      return ctx.t("say_nothing");
    },
    render,
    destroy: stop,
  });
})();
