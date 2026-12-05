(() => {
  const RESYNC_MS = 10 * 60 * 1000;
  const SAMPLES = 3;
  let offset = 0;

  async function sample() {
    const sent = Date.now();
    const res = await fetch("/api/clock", { cache: "no-store", credentials: "same-origin" });
    const received = Date.now();
    const body = await res.json();
    if (!res.ok || !Number.isFinite(body.now)) throw new Error("clock");
    return { offset: body.now * 1000 - (sent + received) / 2, rtt: received - sent };
  }

  async function sync() {
    const results = [];
    for (let i = 0; i < SAMPLES; i++) {
      try { results.push(await sample()); } catch (err) { console.warn("server clock", err); }
    }
    if (!results.length) return;
    results.sort((a, b) => a.rtt - b.rtt);
    offset = results[0].offset;
    document.dispatchEvent(new CustomEvent("nuxiva:clock", { detail: { offset } }));
  }

  window.NuxivaClock = { now: () => (Date.now() + offset) / 1000, get offsetMs() { return offset; }, sync };
  sync();
  setInterval(sync, RESYNC_MS);
})();
