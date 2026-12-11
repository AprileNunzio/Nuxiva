const PAGE_W = 1600, PAGE_H = 900;
const FONT = '"Segoe Print","Bradley Hand","Comic Sans MS","Chalkboard SE",cursive', BG = "#12211b";
const MONO = '"DejaVu Sans Mono","Cascadia Mono",Consolas,monospace', SANS = '"Segoe UI",Roboto,Arial,sans-serif';
const COLORS = ["#f4f4f0", "#ffd166", "#ff4d6a", "#7cfc9a", "#29e0ff"];
const WIDTHS = { s: 4, m: 9, l: 18 };
const CALLOUT = { info: ["#29e0ff", "ⓘ"], tip: ["#7cfc9a", "✱"], warning: ["#ff4d6a", "!"], definition: ["#ffd166", "§"], formula: ["#c792ea", "∑"], example: ["#f4a261", "✎"] };
const SERIES = ["#29e0ff", "#ffd166", "#ff4d6a", "#7cfc9a", "#c792ea", "#f4a261", "#90e0ef", "#e9c46a"];
const icon = (name) => (window.NuxivaIcons ? window.NuxivaIcons.icon(name) : "");
const esc = (s) => String(s ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
const post = (path, body) => fetch(path, { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(body || {}) }).then((r) => r.json()).catch(() => ({}));
const images = new Map();
const IMAGE_SRC = /^data:image\/(?:png|jpeg|webp);base64,[a-z0-9+/]+=*$/i;

function image(it, onload) {
  let img = images.get(it.id);
  if (!img) {
    if (typeof it.src !== "string" || it.src.length > 12e6 || !IMAGE_SRC.test(it.src)) return null;
    img = new Image();
    img.onload = onload;
    img.src = it.src;
    images.set(it.id, img);
  }
  return img.complete && img.naturalWidth ? img : null;
}

function roundRect(g, x, y, w, h, r) {
  g.beginPath();
  g.moveTo(x + r, y); g.arcTo(x + w, y, x + w, y + h, r); g.arcTo(x + w, y + h, x, y + h, r);
  g.arcTo(x, y + h, x, y, r); g.arcTo(x, y, x + w, y, r); g.closePath();
}

function niceStep(span) {
  const raw = span / 8, mag = Math.pow(10, Math.floor(Math.log10(raw))), n = raw / mag;
  return (n < 1.5 ? 1 : n < 3.5 ? 2 : n < 7.5 ? 5 : 10) * mag;
}

function drawPlot(g, it) {
  const pad = 46, x0 = it.x + pad, y0 = it.y + (it.title ? 40 : 14), w = it.w - pad - 14, h = it.h - (y0 - it.y) - 34;
  const sx = (v) => x0 + ((v - it.xmin) / (it.xmax - it.xmin)) * w, sy = (v) => y0 + h - ((v - it.ymin) / (it.ymax - it.ymin)) * h;
  g.save();
  g.fillStyle = "rgba(0,0,0,.25)"; g.fillRect(it.x, it.y, it.w, it.h);
  if (it.title) { g.fillStyle = "#ffd166"; g.font = `26px ${SANS}`; g.textBaseline = "top"; g.fillText(it.title, it.x + 12, it.y + 8); }
  g.font = `14px ${MONO}`; g.lineWidth = 1;
  for (const [lo, hi, axis] of [[it.xmin, it.xmax, "x"], [it.ymin, it.ymax, "y"]]) {
    const step = niceStep(hi - lo);
    for (let v = Math.ceil(lo / step) * step; v <= hi + 1e-9; v += step) {
      g.strokeStyle = "rgba(255,255,255,.08)"; g.beginPath();
      if (axis === "x") { g.moveTo(sx(v), y0); g.lineTo(sx(v), y0 + h); } else { g.moveTo(x0, sy(v)); g.lineTo(x0 + w, sy(v)); }
      g.stroke();
      g.fillStyle = "rgba(255,255,255,.55)";
      const label = Math.abs(v) < 1e-9 ? "0" : +v.toPrecision(3) + "";
      if (axis === "x") { g.textBaseline = "top"; g.fillText(label, sx(v) - 8, y0 + h + 6); } else { g.textBaseline = "middle"; g.fillText(label, it.x + 4, sy(v)); }
    }
  }
  g.strokeStyle = "rgba(255,255,255,.6)"; g.lineWidth = 2; g.beginPath();
  if (it.ymin <= 0 && it.ymax >= 0) { g.moveTo(x0, sy(0)); g.lineTo(x0 + w, sy(0)); }
  if (it.xmin <= 0 && it.xmax >= 0) { g.moveTo(sx(0), y0); g.lineTo(sx(0), y0 + h); }
  g.stroke();
  g.beginPath(); g.rect(x0, y0, w, h); g.clip();
  it.series.forEach((s) => {
    g.strokeStyle = s.color; g.lineWidth = 3; g.beginPath();
    let pen = false;
    for (const [px, py] of s.points) {
      if (py === null || py === undefined) { pen = false; continue; }
      pen ? g.lineTo(sx(px), sy(py)) : g.moveTo(sx(px), sy(py));
      pen = true;
    }
    g.stroke();
  });
  g.restore();
  g.font = `18px ${MONO}`; g.textBaseline = "top";
  it.series.forEach((s, i) => { g.fillStyle = s.color; g.fillText(s.label, x0 + 10, y0 + 8 + i * 24); });
}

function drawChart(g, it) {
  const top = it.y + (it.title ? 44 : 14), h = it.h - (top - it.y) - 40, max = Math.max(...it.values.map(Math.abs), 1e-9);
  g.save();
  g.fillStyle = "rgba(0,0,0,.25)"; g.fillRect(it.x, it.y, it.w, it.h);
  if (it.title) { g.fillStyle = "#ffd166"; g.font = `26px ${SANS}`; g.textBaseline = "top"; g.fillText(it.title, it.x + 12, it.y + 8); }
  g.font = `16px ${SANS}`;
  if (it.kind === "pie") {
    const total = it.values.reduce((a, b) => a + b, 0), cx = it.x + it.h / 2 + 10, cy = top + h / 2, r = Math.min(h / 2, it.w / 3);
    let a = -Math.PI / 2;
    it.values.forEach((v, i) => {
      const da = (v / total) * Math.PI * 2;
      g.fillStyle = SERIES[i % SERIES.length]; g.beginPath(); g.moveTo(cx, cy); g.arc(cx, cy, r, a, a + da); g.closePath(); g.fill();
      g.textBaseline = "middle";
      g.fillRect(cx + r + 30, top + 9 + i * 26, 14, 14);
      g.fillStyle = "#f4f4f0";
      g.fillText(`${it.labels[i]} ${Math.round((v / total) * 100)}%`, cx + r + 52, top + 16 + i * 26);
      a += da;
    });
  } else {
    const left = it.x + 20, w = it.w - 40, n = it.values.length, slot = w / n, base = top + h;
    g.strokeStyle = "rgba(255,255,255,.5)"; g.beginPath(); g.moveTo(left, base); g.lineTo(left + w, base); g.stroke();
    const ys = it.values.map((v) => base - (Math.max(v, 0) / max) * (h - 24));
    it.values.forEach((v, i) => {
      const cx = left + slot * i + slot / 2;
      if (it.kind === "bar") { g.fillStyle = SERIES[i % SERIES.length]; g.fillRect(cx - slot * 0.32, ys[i], slot * 0.64, base - ys[i]); }
      g.fillStyle = "#f4f4f0"; g.textAlign = "center"; g.textBaseline = "bottom"; g.fillText(+v.toPrecision(4) + "", cx, ys[i] - 4);
      g.textBaseline = "top"; g.fillText(it.labels[i], cx, base + 8); g.textAlign = "left";
    });
    if (it.kind === "line") {
      g.strokeStyle = SERIES[0]; g.lineWidth = 3; g.beginPath();
      ys.forEach((y, i) => { const cx = left + slot * i + slot / 2; i ? g.lineTo(cx, y) : g.moveTo(cx, y); });
      g.stroke();
    }
  }
  g.restore();
}

function drawTable(g, it) {
  const cols = Math.max(it.header.length, ...it.rows.map((r) => r.length), 1), rowH = it.size * 1.6, w = it.w / cols;
  let y = it.y;
  g.save();
  g.textBaseline = "middle";
  if (it.title) { g.fillStyle = "#ffd166"; g.font = `${it.size + 4}px ${SANS}`; g.fillText(it.title, it.x, y + it.size * 0.7); y += it.size * 1.4; }
  const rows = it.header.length ? [it.header, ...it.rows] : it.rows;
  rows.forEach((row, r) => {
    const head = r === 0 && it.header.length;
    g.fillStyle = head ? "rgba(41,224,255,.18)" : r % 2 ? "rgba(255,255,255,.04)" : "rgba(0,0,0,.15)";
    g.fillRect(it.x, y, it.w, rowH);
    g.font = `${head ? "bold " : ""}${it.size}px ${SANS}`;
    g.fillStyle = head ? "#29e0ff" : "#f4f4f0";
    row.forEach((cell, c) => { g.save(); g.beginPath(); g.rect(it.x + c * w, y, w - 6, rowH); g.clip(); g.fillText(cell, it.x + c * w + 10, y + rowH / 2); g.restore(); });
    y += rowH;
  });
  g.strokeStyle = "rgba(255,255,255,.2)"; g.strokeRect(it.x, it.y + (it.title ? it.size * 1.4 : 0), it.w, y - it.y - (it.title ? it.size * 1.4 : 0));
  g.restore();
}

function drawCallout(g, it, appear) {
  const [ink, icon] = CALLOUT[it.kind] || CALLOUT.info;
  g.save();
  g.globalAlpha = appear;
  g.translate(it.x + it.w / 2, it.y + it.h / 2); g.scale(0.92 + 0.08 * appear, 0.92 + 0.08 * appear); g.translate(-(it.x + it.w / 2), -(it.y + it.h / 2));
  roundRect(g, it.x, it.y, it.w, it.h, 16);
  g.fillStyle = "rgba(6,20,26,.92)"; g.fill();
  g.strokeStyle = ink; g.lineWidth = 3; g.stroke();
  g.fillStyle = ink; g.fillRect(it.x, it.y + 12, 6, it.h - 24);
  g.textBaseline = "top"; g.font = `bold 28px ${SANS}`; g.fillText(`${icon}  ${it.title}`, it.x + 22, it.y + 14);
  g.font = `${it.size}px ${SANS}`; g.fillStyle = "#eef9ff";
  it.lines.forEach((line, i) => g.fillText(line, it.x + 22, it.y + 56 + i * it.size * 1.35));
  g.restore();
}

function drawMark(g, it) {
  const x = Math.min(it.x1, it.x2), y = Math.min(it.y1, it.y2), w = Math.abs(it.x2 - it.x1), h = Math.abs(it.y2 - it.y1);
  g.save();
  g.strokeStyle = g.fillStyle = it.color; g.lineWidth = it.width;
  if (it.style === "highlight") { g.globalAlpha = 0.28; g.fillRect(x - 6, y - 2, w + 12, h + 4); }
  else if (it.style === "underline") { g.beginPath(); g.moveTo(x, y + h + 4); g.lineTo(x + w, y + h + 4); g.stroke(); }
  else if (it.style === "wavy") { g.beginPath(); for (let i = 0; i <= w; i += 10) { const yy = y + h + 4 + (i % 20 ? 4 : -4); i ? g.lineTo(x + i, yy) : g.moveTo(x, yy); } g.stroke(); }
  else if (it.style === "circle") { g.beginPath(); g.ellipse(x + w / 2, y + h / 2, w / 2 + 18, h / 2 + 14, -0.04, 0, Math.PI * 2); g.stroke(); }
  else if (it.style === "box") { roundRect(g, x - 10, y - 8, w + 20, h + 16, 8); g.stroke(); }
  else if (it.style === "strike") { g.beginPath(); g.moveTo(x, y + h / 2); g.lineTo(x + w, y + h / 2); g.stroke(); }
  g.restore();
}

function paint(g, items, view, reveal, appear, onImage) {
  g.setTransform(1, 0, 0, 1, 0, 0);
  g.clearRect(0, 0, g.canvas.width, g.canvas.height);
  g.setTransform(view.k, 0, 0, view.k, view.ox, view.oy);
  g.lineCap = g.lineJoin = "round";
  for (const it of items) {
    g.globalCompositeOperation = it.type === "erase" ? "destination-out" : "source-over";
    g.strokeStyle = g.fillStyle = it.color || "#f4f4f0";
    g.lineWidth = it.width || 4;
    if (it.type === "stroke" || it.type === "erase") {
      const pts = it.points;
      g.beginPath();
      g.moveTo(pts[0][0], pts[0][1]);
      if (pts.length === 1) g.lineTo(pts[0][0] + 0.1, pts[0][1]);
      else if (pts.length === 2) g.lineTo(pts[1][0], pts[1][1]);
      else {
        for (let i = 1; i < pts.length - 1; i++) g.quadraticCurveTo(pts[i][0], pts[i][1], (pts[i][0] + pts[i + 1][0]) / 2, (pts[i][1] + pts[i + 1][1]) / 2);
        g.lineTo(pts[pts.length - 1][0], pts[pts.length - 1][1]);
      }
      g.stroke();
    } else if (it.type === "text") {
      g.font = `${it.size}px ${FONT}`;
      g.textBaseline = "top";
      const shown = reveal && reveal(it) < it.text.length ? it.text.slice(0, Math.floor(reveal(it))) : it.text;
      g.fillText(shown, it.x, it.y);
    } else if (it.type === "line" || it.type === "arrow") {
      g.beginPath(); g.moveTo(it.x1, it.y1); g.lineTo(it.x2, it.y2); g.stroke();
      if (it.type === "arrow") {
        const a = Math.atan2(it.y2 - it.y1, it.x2 - it.x1), n = 12 + it.width * 2;
        g.beginPath(); g.moveTo(it.x2, it.y2);
        g.lineTo(it.x2 - n * Math.cos(a - 0.45), it.y2 - n * Math.sin(a - 0.45));
        g.moveTo(it.x2, it.y2);
        g.lineTo(it.x2 - n * Math.cos(a + 0.45), it.y2 - n * Math.sin(a + 0.45));
        g.stroke();
      }
    } else if (it.type === "rect") {
      g.strokeRect(Math.min(it.x1, it.x2), Math.min(it.y1, it.y2), Math.abs(it.x2 - it.x1), Math.abs(it.y2 - it.y1));
    } else if (it.type === "ellipse") {
      g.beginPath();
      g.ellipse((it.x1 + it.x2) / 2, (it.y1 + it.y2) / 2, Math.abs(it.x2 - it.x1) / 2 || 1, Math.abs(it.y2 - it.y1) / 2 || 1, 0, 0, Math.PI * 2);
      g.stroke();
    } else if (it.type === "mark") {
      drawMark(g, it);
    } else if (it.type === "callout") {
      drawCallout(g, it, appear ? appear(it) : 1);
    } else if (it.type === "formula") {
      g.font = `${it.size}px ${MONO}`; g.textBaseline = "top";
      let left = it.x;
      if (it.label) { g.fillStyle = "#ffd166"; g.fillText(it.label, it.x, it.y + ((it.lines.length - 1) * it.size * 1.25) / 2); left += g.measureText(it.label + "  ").width; }
      g.fillStyle = it.color;
      it.lines.forEach((line, i) => g.fillText(line, left, it.y + i * it.size * 1.25));
    } else if (it.type === "image") {
      const img = image(it, onImage);
      g.save(); g.globalAlpha = appear ? appear(it) : 1;
      if (img) {
        const ratio = Math.min(it.w / img.naturalWidth, it.h / img.naturalHeight), w = img.naturalWidth * ratio, h = img.naturalHeight * ratio;
        g.drawImage(img, it.x, it.y, w, h);
        g.strokeStyle = "rgba(255,255,255,.35)"; g.lineWidth = 2; g.strokeRect(it.x, it.y, w, h);
        if (it.caption) { g.fillStyle = "rgba(255,255,255,.7)"; g.font = `18px ${SANS}`; g.textBaseline = "top"; g.fillText(it.caption, it.x, it.y + h + 8); }
      } else { g.strokeStyle = "rgba(255,255,255,.2)"; g.strokeRect(it.x, it.y, it.w, it.h); }
      g.restore();
    } else if (it.type === "plot") {
      drawPlot(g, it);
    } else if (it.type === "chart") {
      drawChart(g, it);
    } else if (it.type === "table") {
      drawTable(g, it);
    }
  }
  g.globalCompositeOperation = "source-over";
}
