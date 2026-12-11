export const overlayMethods = {
  renderOverlay(isSimulated) {
    if (!this.ctx || !this.canvasElement) return;
    const w = this.canvasElement.width;
    const h = this.canvasElement.height;

    if (isSimulated) {
      this.ctx.fillStyle = "#070c18";
      this.ctx.fillRect(0, 0, w, h);
    }

    this.ctx.strokeStyle = "rgba(0, 240, 255, 0.12)";
    this.ctx.lineWidth = 1;
    for (let x = 40; x < w; x += 40) {
      this.ctx.beginPath();
      this.ctx.moveTo(x, 0);
      this.ctx.lineTo(x, h);
      this.ctx.stroke();
    }
    for (let y = 40; y < h; y += 40) {
      this.ctx.beginPath();
      this.ctx.moveTo(0, y);
      this.ctx.lineTo(w, y);
      this.ctx.stroke();
    }

    const faceCX = w * 0.5;
    const faceCY = h * 0.38;
    const faceR = Math.min(w, h) * 0.22;

    this.ctx.strokeStyle = this.state.isLookingAtScreen ? "#10b981" : "#f43f5e";
    this.ctx.lineWidth = 2;
    this.ctx.beginPath();
    this.ctx.arc(faceCX, faceCY, faceR, 0, Math.PI * 2);
    this.ctx.stroke();

    const eyeOffset = faceR * 0.42;
    const eyeY = faceCY - faceR * 0.12;

    this.drawEye(faceCX - eyeOffset, eyeY, 14, this.state.gazeDirection, this.state.eyesClosed);
    this.drawEye(faceCX + eyeOffset, eyeY, 14, this.state.gazeDirection, this.state.eyesClosed);

    this.drawHandSkeleton(w, h);

    this.ctx.fillStyle = "rgba(5, 8, 17, 0.75)";
    this.ctx.fillRect(10, 10, w - 20, 26);
    this.ctx.fillStyle = "#00f0ff";
    this.ctx.font = "12px 'Space Grotesk', sans-serif";
    this.ctx.fillText(`FPS: ${this.state.fps} | SGUARDO: ${this.state.isLookingAtScreen ? "ATTIVO" : "DISTOLTO"} | ATTENZIONE: ${Math.round(this.state.attentionScore * 100)}%`, 18, 27);

    if (this.state.currentGesture !== "none" && Date.now() - this.state.lastGestureTime < 2500) {
      this.ctx.fillStyle = "rgba(16, 185, 129, 0.25)";
      this.ctx.strokeStyle = "#10b981";
      this.ctx.lineWidth = 2;
      this.ctx.fillRect(w * 0.2, h - 55, w * 0.6, 38);
      this.ctx.strokeRect(w * 0.2, h - 55, w * 0.6, 38);

      this.ctx.fillStyle = "#fff";
      this.ctx.font = "bold 14px 'Space Grotesk', sans-serif";
      this.ctx.textAlign = "center";
      this.ctx.fillText(`GESTO: ${this.state.currentGesture.toUpperCase()} (${Math.round(this.state.gestureConfidence * 100)}%)`, w * 0.5, h - 31);
      this.ctx.textAlign = "start";
    }
  },

  drawEye(x, y, radius, direction, isClosed) {
    this.ctx.save();
    if (isClosed) {
      this.ctx.strokeStyle = "#f43f5e";
      this.ctx.lineWidth = 3;
      this.ctx.beginPath();
      this.ctx.moveTo(x - radius, y);
      this.ctx.lineTo(x + radius, y);
      this.ctx.stroke();
    } else {
      this.ctx.strokeStyle = "#00f0ff";
      this.ctx.lineWidth = 1.5;
      this.ctx.beginPath();
      this.ctx.arc(x, y, radius, 0, Math.PI * 2);
      this.ctx.stroke();

      let pupilX = x;
      let pupilY = y;
      if (direction === "left") pupilX -= 4;
      if (direction === "right") pupilX += 4;
      if (direction === "up") pupilY -= 3;
      if (direction === "down") pupilY += 3;

      this.ctx.fillStyle = "#34d399";
      this.ctx.beginPath();
      this.ctx.arc(pupilX, pupilY, radius * 0.45, 0, Math.PI * 2);
      this.ctx.fill();

      this.ctx.strokeStyle = "rgba(52, 211, 153, 0.4)";
      this.ctx.lineWidth = 1;
      this.ctx.beginPath();
      this.ctx.moveTo(pupilX, pupilY);
      this.ctx.lineTo(pupilX + (pupilX - x) * 3, pupilY + (pupilY - y) * 3);
      this.ctx.stroke();
    }
    this.ctx.restore();
  },

  drawHandSkeleton(w, h) {
    const handX = w * 0.78;
    const handY = h * 0.72;

    this.ctx.save();
    this.ctx.fillStyle = "#00f0ff";
    this.ctx.strokeStyle = "rgba(0,240,255,0.7)";
    this.ctx.lineWidth = 2;

    const joints = [
      { x: handX, y: handY }, // Polso
      { x: handX - 25, y: handY - 30 }, // Pollice
      { x: handX - 10, y: handY - 45 }, // Indice
      { x: handX + 6, y: handY - 50 },  // Medio
      { x: handX + 22, y: handY - 44 }, // Anulare
      { x: handX + 35, y: handY - 32 }  // Mignolo
    ];

    joints.slice(1).forEach(j => {
      this.ctx.beginPath();
      this.ctx.moveTo(joints[0].x, joints[0].y);
      this.ctx.lineTo(j.x, j.y);
      this.ctx.stroke();

      this.ctx.beginPath();
      this.ctx.arc(j.x, j.y, 4, 0, Math.PI * 2);
      this.ctx.fill();
    });

    this.ctx.beginPath();
    this.ctx.arc(joints[0].x, joints[0].y, 6, 0, Math.PI * 2);
    this.ctx.fill();

    this.ctx.restore();
  }
};
