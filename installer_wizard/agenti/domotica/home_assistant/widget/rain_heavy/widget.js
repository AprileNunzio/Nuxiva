(() => {
  const f = NuxivaFamily.list({ icon: "rain" });
  NuxivaDesk.register("rain_heavy", { headline: f.headline, render: f.render });
})();
