(() => {
  const f = NuxivaFamily.list({ icon: "therm" });
  NuxivaDesk.register("cold_alert", { headline: f.headline, render: f.render });
})();
