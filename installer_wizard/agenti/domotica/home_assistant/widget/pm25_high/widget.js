(() => {
  const f = NuxivaFamily.list({ icon: "fog" });
  NuxivaDesk.register("pm25_high", { headline: f.headline, render: f.render });
})();
