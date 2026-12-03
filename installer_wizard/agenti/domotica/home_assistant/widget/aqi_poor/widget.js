(() => {
  const f = NuxivaFamily.list({ icon: "wind" });
  NuxivaDesk.register("aqi_poor", { headline: f.headline, render: f.render });
})();
