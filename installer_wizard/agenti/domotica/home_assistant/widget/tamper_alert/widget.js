(() => {
  const f = NuxivaFamily.list({ icon: "shield" });
  NuxivaDesk.register("tamper_alert", { headline: f.headline, render: f.render });
})();
