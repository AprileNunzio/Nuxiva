(() => {
  const f = NuxivaFamily.list({ icon: "fog" });
  NuxivaDesk.register("pm10_high", { headline: f.headline, render: f.render });
})();
