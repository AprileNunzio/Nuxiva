(() => {
  const f = NuxivaFamily.list({ icon: "wind" });
  NuxivaDesk.register("wind_strong", { headline: f.headline, render: f.render });
})();
