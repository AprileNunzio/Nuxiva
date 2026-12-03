(() => {
  const f = NuxivaFamily.list({ icon: "wifi" });
  NuxivaDesk.register("signal_weak", { headline: f.headline, render: f.render });
})();
