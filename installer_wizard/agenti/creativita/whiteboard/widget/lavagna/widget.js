function mount(el, d, ctx) {
  if (el._lv) el._lv.stop();
  document.body.classList.add("desk-whiteboard");
  const t = new Proxy({ types: new Proxy({}, { get: (_, k) => ctx.t(`type_${k}`) }) }, {
    get: (o, k) => (k in o ? o[k] : ctx.t(String(k).replace(/[A-Z]/g, (c) => `_${c.toLowerCase()}`))),
  });

  el.innerHTML = `<div class="lv">
    <div class="lv-bar">
      <button data-t="pen" class="on" title="${esc(t.pen)}">${icon("pen")}</button>
      <button data-t="eraser" title="${esc(t.eraser)}">⌫</button>
      <button data-t="text" title="${esc(t.text)}">${icon("text")}</button>
      <span class="lv-sep"></span>
      ${COLORS.map((c) => `<button data-c="${c}" class="lv-dot" style="--c:${c}" title="${esc(t.color)}"></button>`).join("")}
      <span class="lv-sep"></span>
      <button data-w="s">·</button>
      <button data-w="m" class="on">●</button>
      <button data-w="l">⬤</button>
      <span class="lv-sep"></span>
      <button data-a="undo" title="${esc(t.undo)}">↶</button>
      <button data-a="clear" title="${esc(t.clear)}">⌧</button>
      <span class="lv-sep"></span>
      <button data-a="save" title="${esc(t.saveTitle)}">${icon("file")}<span>${esc(t.save)}</span></button>
      <button data-a="load" title="${esc(t.loadTitle)}">${icon("list")}<span>${esc(t.load)}</span></button>
      <span class="lv-sep"></span>
      <button data-a="ai-toggle" class="lv-ai-btn active" title="${esc(t.aiTitle)}">${esc(t.aiOn)}</button>
      <button id="lv-mic-btn" title="${esc(t.micTitle)}">${esc(t.micOff)}</button>
      <span class="lv-sep"></span>
      <div class="lv-page-ctrl">
        <button data-a="prev-page" title="${esc(t.prev)}">◀</button>
        <span class="lv-page-badge" id="lv-page-num">${esc(t.page)} 1 / 1</span>
        <button data-a="next-page" title="${esc(t.next)}">▶</button>
        <button data-a="new-page" title="${esc(t.newPage)}">+</button>
        <button data-a="del-page" title="${esc(t.delPage)}" style="display:none">− ${esc(t.page)}</button>
      </div>
      <span class="lv-sep"></span>
      <button data-a="pdf" title="${esc(t.pdfTitle)}">${icon("doc")}<span>PDF</span></button>
      <button data-a="print" title="${esc(t.printTitle)}">${icon("printer")}<span>${esc(t.print)}</span></button>
      <span class="lv-fill"></span>
      <button data-a="full" title="${esc(t.full)}">${icon("expand")}</button>
      <button data-a="close" title="${esc(t.close)}">${icon("close")}</button>
    </div>
    <div class="lv-stage">
      <canvas class="lv-canvas"></canvas>
      <input class="lv-input" maxlength="200" hidden>
    </div>
    <div class="lv-nuxiva"><div class="lv-orb"></div><div class="lv-says" hidden></div></div>
    <div class="lv-modal-mask" style="display:none">
      <div class="lv-modal">
        <div class="lv-modal-head"><h3>${icon("printer")}${esc(t.printHead)}</h3><button data-m="close" class="lv-modal-x">${icon("close")}</button></div>
        <div class="lv-modal-body" id="lv-printer-list"><div class="lv-modal-note">${esc(t.searching)}</div></div>
        <div class="lv-modal-foot">
          <button data-m="close" class="lv-btn-plain">${esc(t.cancel)}</button>
          <button data-m="submit" class="lv-btn-action">${esc(t.confirm)}</button>
        </div>
      </div>
    </div>
    <div class="lv-modal-mask lv-boards" style="display:none">
      <div class="lv-modal">
        <div class="lv-modal-head"><h3>${icon("list")}${esc(t.boardsHead)}</h3><button data-b="close" class="lv-modal-x">${icon("close")}</button></div>
        <form class="lv-save-row"><input class="lv-name" maxlength="60" autocomplete="off" spellcheck="false" placeholder="${esc(t.namePlaceholder)}"><button type="submit" class="lv-btn-action">${esc(t.save)}</button></form>
        <div class="lv-modal-body lv-board-list"><div class="lv-modal-note">${esc(t.searching)}</div></div>
      </div>
    </div>
    <div class="lv-toast" style="display:none" id="lv-toast"></div>
  </div>`;

  const stage = el.querySelector(".lv-stage"), canvas = el.querySelector("canvas"), g = canvas.getContext("2d");
  const input = el.querySelector(".lv-input"), says = el.querySelector(".lv-says"), orb = el.querySelector(".lv-orb");
  const pageBadge = el.querySelector("#lv-page-num"), delPageBtn = el.querySelector('[data-a="del-page"]');
  const aiBtn = el.querySelector('[data-a="ai-toggle"]');
  const modalMask = el.querySelector(".lv-modal-mask"), printerList = el.querySelector("#lv-printer-list");
  const toast = el.querySelector("#lv-toast");
  const boards = el.querySelector(".lv-boards"), boardList = el.querySelector(".lv-board-list"), boardName = el.querySelector(".lv-name");

  const st = {
    items: [], rev: 0, tool: "pen", ink: COLORS[0], width: WIDTHS.m,
    seen: new Map(), first: true, view: { k: 1, ox: 0, oy: 0 }, drawing: null, said: "",
    timers: [], raf: 0, page: 0, pages: 1, ai_enabled: true,
    evalTimer: 0, snapTimer: 0, toastTimer: 0, armed: 0, selectedPrinter: "pdf_export", polling: false, pointer: null, delArmed: ""
  };
  const key = "lavagna";
  const ANIMATED = new Set(["text", "callout", "image"]);

  const showToast = (msg) => {
    toast.textContent = msg;
    toast.style.display = "block";
    clearTimeout(st.toastTimer);
    st.toastTimer = setTimeout(() => { toast.style.display = "none"; }, 4000);
  };

  const reveal = (it) => {
    if (it.by !== "nuxiva" || !st.seen.has(it.id)) return it.text ? it.text.length : 0;
    return (performance.now() - st.seen.get(it.id)) * 0.045;
  };
  const appear = (it) => (st.seen.has(it.id) ? Math.min(1, (performance.now() - st.seen.get(it.id)) / 450) : 1);
  const animating = () => st.items.some((i) => i.by === "nuxiva" && st.seen.has(i.id) &&
    ((i.type === "text" && reveal(i) < i.text.length) || (i.type !== "text" && appear(i) < 1)));

  const redraw = () => {
    const live = st.drawing ? [...st.items, st.drawing] : st.items;
    paint(g, live, st.view, reveal, appear, redraw);
    const busy = animating();
    orb.classList.toggle("busy", busy);
    cancelAnimationFrame(st.raf);
    if (busy) st.raf = requestAnimationFrame(redraw);
  };

  const fit = () => {
    const r = stage.getBoundingClientRect(), dpr = window.devicePixelRatio || 1;
    const W = r.width || window.innerWidth, H = r.height || window.innerHeight;
    const k = Math.min(W / PAGE_W, H / PAGE_H);
    st.css = { k, ox: (W - PAGE_W * k) / 2, oy: (H - PAGE_H * k) / 2 };
    st.view = { k: k * dpr, ox: st.css.ox * dpr, oy: st.css.oy * dpr };
    canvas.style.width = `${W}px`;
    canvas.style.height = `${H}px`;
    canvas.width = Math.round(W * dpr);
    canvas.height = Math.round(H * dpr);
    redraw();
  };

  const point = (e) => {
    const r = canvas.getBoundingClientRect(), c = st.css || { k: 1, ox: 0, oy: 0 };
    const x = (e.clientX - r.left - c.ox) / c.k, y = (e.clientY - r.top - c.oy) / c.k;
    return [Math.round(Math.max(0, Math.min(PAGE_W, x)) * 10) / 10, Math.round(Math.max(0, Math.min(PAGE_H, y)) * 10) / 10];
  };

  const takeSnapshot = () => {
    const c = document.createElement("canvas");
    c.width = 1280; c.height = 720;
    const s = c.getContext("2d");
    s.fillStyle = BG; s.fillRect(0, 0, 1280, 720);
    const layer = document.createElement("canvas");
    layer.width = 1280; layer.height = 720;
    paint(layer.getContext("2d"), st.items, { k: 0.8, ox: 0, oy: 0 }, null, null, () => {});
    s.drawImage(layer, 0, 0);
    return post("/api/board/snapshot", { image: c.toDataURL("image/jpeg", 0.78) });
  };

  const scheduleSnapshot = () => {
    clearTimeout(st.snapTimer);
    st.snapTimer = setTimeout(takeSnapshot, 1200);
  };

  const triggerAutonomousEval = () => {
    if (!st.ai_enabled) return;
    clearTimeout(st.evalTimer);
    st.evalTimer = setTimeout(() => {
      takeSnapshot().then(() => post("/api/board/auto_evaluate")).then((res) => {
        if (res && res.evaluated) poll();
      });
    }, 3500);
  };

  const updateAiButton = () => {
    aiBtn.classList.toggle("active", st.ai_enabled);
    aiBtn.classList.toggle("inactive", !st.ai_enabled);
    aiBtn.textContent = st.ai_enabled ? t.aiOn : t.aiOff;
  };

  const updatePageBadge = () => {
    pageBadge.textContent = `${t.page} ${st.page + 1} / ${Math.max(1, st.pages)}`;
    delPageBtn.style.display = st.pages > 1 ? "inline-flex" : "none";
  };

  const apply = (data) => {
    if (data.same) return;
    const fresh = new Set(data.items.map((i) => i.id));
    for (const it of data.items) {
      if (!st.first && it.by === "nuxiva" && ANIMATED.has(it.type) && !st.seen.has(it.id) && !st.items.some((o) => o.id === it.id)) {
        st.seen.set(it.id, performance.now());
      }
    }
    for (const id of [...st.seen.keys()]) if (!fresh.has(id)) st.seen.delete(id);
    for (const id of [...images.keys()]) if (!fresh.has(id)) images.delete(id);
    st.first = false;
    st.items = data.items;
    st.rev = data.rev;
    st.page = Number(data.page || 0);
    st.pages = Number(data.pages || 1);
    st.ai_enabled = data.ai_enabled !== undefined ? Boolean(data.ai_enabled) : st.ai_enabled;
    updateAiButton();
    updatePageBadge();
    if (data.says && data.says !== st.said) {
      st.said = data.says;
      says.textContent = data.says;
      says.hidden = false;
      clearTimeout(st.timers[0]);
      st.timers[0] = setTimeout(() => { says.hidden = true; }, 25000);
    }
    redraw();
    scheduleSnapshot();
  };

  const poll = () => {
    if (st.polling) return Promise.resolve();
    st.polling = true;
    return fetch(`/api/board?rev=${st.rev}`).then((r) => r.json()).then((data) => { if (data && Array.isArray(data.items)) apply(data); else if (data && data.same) apply(data); }).catch(() => {}).finally(() => { st.polling = false; });
  };
  poll();
  st.timers.push(setInterval(() => { if (!document.hidden) poll(); }, 900));

  const renderBoards = (names) => {
    const list = Array.isArray(names) ? names.filter((n) => typeof n === "string").slice(0, 100) : [];
    boardList.innerHTML = list.length ? list.map((n) => `<div class="lv-board-row" data-name="${esc(n)}"><span>${esc(n)}</span>
      <button type="button" data-bl="load" class="lv-btn-plain">${esc(t.load)}</button><button type="button" data-bl="delete" class="lv-btn-plain lv-del" title="${esc(t.deleteBtn)}">${icon("close")}</button></div>`).join("")
      : `<div class="lv-modal-note">${esc(t.noBoards)}</div>`;
  };
  const openBoards = () => {
    boards.style.display = "flex";
    boardName.value = "";
    st.delArmed = "";
    boardList.innerHTML = `<div class="lv-modal-note">${esc(t.searching)}</div>`;
    fetch("/api/board/list").then((r) => r.json()).then((res) => renderBoards(res && res.boards)).catch(() => { boardList.innerHTML = `<div class="lv-modal-note lv-err">${esc(t.error)}</div>`; });
    setTimeout(() => boardName.focus(), 0);
  };
  const closeBoards = () => { boards.style.display = "none"; };
  boards.querySelector(".lv-save-row").addEventListener("submit", (e) => {
    e.preventDefault();
    const name = boardName.value.trim();
    if (!name) return;
    post("/api/board/save", { name }).then((res) => { showToast(res && res.name ? t.saved : `${t.error}: ${(res && res.detail) || ""}`); if (res && res.name) closeBoards(); poll(); });
  });
  boards.addEventListener("click", (e) => {
    if (e.target === boards || e.target.closest('[data-b="close"]')) { closeBoards(); return; }
    const b = e.target.closest("[data-bl]");
    if (!b) return;
    const name = b.closest(".lv-board-row").dataset.name;
    if (b.dataset.bl === "load") {
      post("/api/board/load", { name }).then((res) => { showToast(res && res.detail ? `${t.error}: ${res.detail}` : t.loaded); closeBoards(); poll(); });
    } else if (st.delArmed !== name) {
      st.delArmed = name;
      b.textContent = t.sure;
      b.classList.add("armed");
    } else {
      st.delArmed = "";
      post("/api/board/delete_save", { name }).then((res) => renderBoards(res && res.boards));
    }
  });

  const onKey = (e) => {
    if (!el.isConnected || e.target.closest && e.target.closest("input, textarea")) return;
    if (e.key === "Escape") { closeBoards(); modalMask.style.display = "none"; input.hidden = true; return; }
    if ((e.ctrlKey || e.metaKey) && !e.shiftKey && e.key.toLowerCase() === "z") { e.preventDefault(); post("/api/board/undo").then(poll); }
  };
  document.addEventListener("keydown", onKey);

  canvas.addEventListener("pointerdown", (e) => {
    if (e.button > 0 || (st.pointer !== null && st.pointer !== e.pointerId)) return;
    const p = point(e);
    if (st.tool === "text") {
      input.hidden = false;
      input.style.left = `${(e.clientX - stage.getBoundingClientRect().left)}px`;
      input.style.top = `${(e.clientY - stage.getBoundingClientRect().top)}px`;
      input.dataset.x = p[0]; input.dataset.y = p[1];
      input.value = "";
      setTimeout(() => input.focus(), 0);
      return;
    }
    canvas.setPointerCapture(e.pointerId);
    st.pointer = e.pointerId;
    st.drawing = { type: st.tool === "eraser" ? "erase" : "stroke", points: [p], color: st.ink, width: st.tool === "eraser" ? st.width * 3 : st.width };
    redraw();
  });

  canvas.addEventListener("pointermove", (e) => {
    if (!st.drawing || e.pointerId !== st.pointer) return;
    const events = typeof e.getCoalescedEvents === "function" ? e.getCoalescedEvents() : [];
    let moved = false;
    for (const ev of events.length ? events : [e]) {
      const p = point(ev), last = st.drawing.points[st.drawing.points.length - 1];
      if (Math.hypot(p[0] - last[0], p[1] - last[1]) < 1.5 || st.drawing.points.length >= 4000) continue;
      st.drawing.points.push(p);
      moved = true;
    }
    if (moved) redraw();
  });

  const finish = (e) => {
    if (e && st.pointer !== null && e.pointerId !== st.pointer) return;
    st.pointer = null;
    const d = st.drawing;
    st.drawing = null;
    if (!d) return;
    st.items = [...st.items, { ...d, by: "user", id: -Date.now() }];
    redraw();
    post("/api/board/stroke", { points: d.points, color: d.color, width: d.width, tool: d.type === "erase" ? "eraser" : "pen" }).then(poll);
    scheduleSnapshot();
    triggerAutonomousEval();
  };

  canvas.addEventListener("pointerup", finish);
  canvas.addEventListener("pointercancel", finish);

  input.addEventListener("keydown", (e) => {
    if (e.key === "Escape") input.hidden = true;
    if (e.key === "Enter" && input.value.trim()) {
      post("/api/board/text", { text: input.value, x: Number(input.dataset.x), y: Number(input.dataset.y), size: 44, color: st.ink }).then(poll);
      input.hidden = true;
      triggerAutonomousEval();
    }
  });

  const openPrinterModal = () => {
    modalMask.style.display = "flex";
    fetch("/api/board/printers").then((r) => r.json()).then((d) => {
      const prs = d.printers || [];
      if (d.default) st.selectedPrinter = d.default;
      if (!prs.length) {
        printerList.innerHTML = `<div class="lv-modal-note">${esc(t.noPrinters)}</div>`;
        return;
      }
      printerList.innerHTML = prs.map((p) => {
        const badgeClass = { laser_2d: "laser", inkjet_2d: "ink", "3d": "threed", engraver: "engraver" }[p.type] || "";
        return `<div class="lv-printer-row ${p.id === st.selectedPrinter ? "selected" : ""}" data-pid="${esc(p.id)}">
          <div class="lv-printer-info">
            <span class="lv-printer-name">${esc(p.name)}</span>
            <span class="lv-printer-meta">${esc(p.address || p.connection)} · ${esc(p.status || "")}</span>
          </div>
          <span class="lv-printer-badge ${badgeClass}">${esc(ctx.t(`type_${p.type}`) || p.type)}</span>
        </div>`;
      }).join("");
    }).catch(() => {
      printerList.innerHTML = `<div class="lv-modal-note lv-err">${esc(t.printersError)}</div>`;
    });
  };

  printerList.addEventListener("click", (e) => {
    const row = e.target.closest(".lv-printer-row");
    if (!row) return;
    printerList.querySelectorAll(".lv-printer-row").forEach((r) => r.classList.remove("selected"));
    row.classList.add("selected");
    st.selectedPrinter = row.dataset.pid;
  });

  modalMask.addEventListener("click", (e) => {
    const btn = e.target.closest("button");
    if (!btn) return;
    if (btn.dataset.m === "close") {
      modalMask.style.display = "none";
    } else if (btn.dataset.m === "submit") {
      btn.disabled = true;
      btn.textContent = t.sending;
      post("/api/board/print", { printer_id: st.selectedPrinter }).then((res) => {
        modalMask.style.display = "none";
        btn.disabled = false;
        btn.textContent = t.confirm;
        showToast((res && res.job && res.job.message) || (res && res.detail ? `${t.error}: ${res.detail}` : t.sent));
      });
    }
  });

  el.querySelector(".lv-bar").addEventListener("click", (e) => {
    const b = e.target.closest("button");
    if (!b) return;
    const pick = (attr, value) => { el.querySelectorAll(`[data-${attr}]`).forEach((x) => x.classList.toggle("on", x === b)); return value; };
    if (b.id === "lv-mic-btn") {
      if (!window.SpeechRecognition && !window.webkitSpeechRecognition) {
        showToast(t.noMic);
        return;
      }
      if (st.listening) {
        st.recognition.stop();
        return;
      }
      const SpeechRec = window.SpeechRecognition || window.webkitSpeechRecognition;
      st.recognition = new SpeechRec();
      st.recognition.lang = t.speech;
      st.recognition.continuous = false;
      st.recognition.interimResults = false;
      st.recognition.onstart = () => { st.listening = true; b.textContent = t.micOn; b.style.color = "#ff4d6a"; };
      st.recognition.onend = () => { st.listening = false; b.textContent = t.micOff; b.style.color = ""; };
      st.recognition.onresult = (event) => {
        const transcript = event.results[0][0].transcript;
        showToast(t.thinking + transcript);
        takeSnapshot().then(() => post("/api/board/ask", { question: transcript })).then(poll);
      };
      st.recognition.start();
      return;
    }
    if (b.dataset.t) {
      st.tool = pick("t", b.dataset.t);
      input.hidden = true;
      canvas.style.cursor = st.tool === "text" ? "text" : "crosshair";
    } else if (b.dataset.c) {
      st.ink = b.dataset.c;
      if (st.tool === "eraser") st.tool = "pen";
      el.querySelectorAll("[data-t]").forEach((x) => x.classList.toggle("on", x.dataset.t === st.tool));
    } else if (b.dataset.w) {
      st.width = WIDTHS[pick("w", b.dataset.w)];
    } else if (b.dataset.a === "undo") {
      post("/api/board/undo").then(poll);
    } else if (b.dataset.a === "clear") {
      if (Date.now() - st.armed > 3000) {
        st.armed = Date.now();
        b.textContent = t.sure;
        setTimeout(() => { b.textContent = "⌧"; }, 3000);
        return;
      }
      st.armed = 0;
      b.textContent = "⌧";
      post("/api/board/clear").then(poll);
    } else if (b.dataset.a === "save" || b.dataset.a === "load") {
      openBoards();
    } else if (b.dataset.a === "ai-toggle") {
      post("/api/board/ai/toggle").then((res) => {
        if (res && res.ai_enabled !== undefined) st.ai_enabled = res.ai_enabled;
        updateAiButton();
        showToast(st.ai_enabled ? t.aiEnabled : t.aiDisabled);
      });
    } else if (b.dataset.a === "prev-page") {
      if (st.page > 0) post("/api/board/page/switch", { page: st.page - 1 }).then(poll);
    } else if (b.dataset.a === "next-page") {
      if (st.page + 1 < st.pages) post("/api/board/page/switch", { page: st.page + 1 }).then(poll);
    } else if (b.dataset.a === "new-page") {
      post("/api/board/page/new").then(poll);
    } else if (b.dataset.a === "del-page") {
      post("/api/board/page/delete", { page: st.page }).then(poll);
    } else if (b.dataset.a === "pdf") {
      const link = document.createElement("a");
      link.href = "/api/board/pdf";
      link.download = "nuxiva_whiteboard.pdf";
      document.body.appendChild(link);
      link.click();
      link.remove();
      showToast(t.pdfStarted);
    } else if (b.dataset.a === "print") {
      openPrinterModal();
    } else if (b.dataset.a === "full") {
      post("/api/desk/fullscreen", { key, on: !el.closest(".widget").classList.contains("fullscreen") });
    } else if (b.dataset.a === "close") {
      post("/api/desk/close", { key });
    }
  });

  const watch = new ResizeObserver(fit);
  watch.observe(stage);
  canvas.style.cursor = "crosshair";
  el._lv = {
    stop() {
      document.body.classList.remove("desk-whiteboard");
      document.removeEventListener("keydown", onKey);
      clearTimeout(st.toastTimer);
      watch.disconnect();
      st.timers.forEach((tm) => { clearInterval(tm); clearTimeout(tm); });
      clearTimeout(st.snapTimer);
      clearTimeout(st.evalTimer);
      if (st.recognition) st.recognition.stop();
      cancelAnimationFrame(st.raf);
    }
  };
  fit();
}

NuxivaDesk.register("lavagna", { render: mount, update() {}, destroy(el) { if (el._lv) el._lv.stop(); } });
