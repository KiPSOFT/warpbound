// YÖRÜNGE — Zero-Dependency Web Audio API Sci-Fi & Starfleet Bridge Sound Engine
(() => {
  class YorungeAudio {
    constructor() {
      this.ctx = null;
      this.master = null;
      this.muted = localStorage.getItem("yorunge_muted") === "1";
      this.started = false;

      // Continuous synth nodes
      this.bridgeGain = null;
      this.thrustGain = null;
      this.thrustFilter = null;
      this.thrustOsc = null;
      this.laserGain = null;
      this.laserOsc = null;
      this.laserNoiseGain = null;
      this.warpGain = null;
      this.warpOsc = null;
      this.warpOsc2 = null;

      this.lastWarpStage = "none";
      this.lastScanTick = 0;
    }

    ensureStarted() {
      if (this.started) {
        if (this.ctx && this.ctx.state === "suspended") {
          this.ctx.resume().catch(() => {});
        }
        return;
      }
      const AC = window.AudioContext || window.webkitAudioContext;
      if (!AC) return;
      this.ctx = new AC();
      this.master = this.ctx.createGain();
      this.master.gain.value = this.muted ? 0 : 0.65;
      this.master.connect(this.ctx.destination);

      // Shared white noise buffer for thrusters, mining crackle & warp whoosh
      const sr = this.ctx.sampleRate;
      const noiseBuf = this.ctx.createBuffer(1, sr * 2, sr);
      const data = noiseBuf.getChannelData(0);
      for (let i = 0; i < data.length; i++) {
        data[i] = Math.random() * 2 - 1;
      }

      // 1. Ambient Engine Core Hum (silent when stationary/docked, fades in only while moving)
      const bridgeFilter = this.ctx.createBiquadFilter();
      bridgeFilter.type = "lowpass";
      bridgeFilter.frequency.value = 175;
      this.bridgeGain = this.ctx.createGain();
      this.bridgeGain.gain.value = 0.0;
      const b1 = this.ctx.createOscillator();
      b1.type = "sine";
      b1.frequency.value = 55;
      const b2 = this.ctx.createOscillator();
      b2.type = "triangle";
      b2.frequency.value = 110.4;
      b1.connect(bridgeFilter);
      b2.connect(bridgeFilter);
      bridgeFilter.connect(this.bridgeGain);
      this.bridgeGain.connect(this.master);
      b1.start();
      b2.start();

      // 2. Impulse Thruster & Boost Continuous Layer
      const tNoise = this.ctx.createBufferSource();
      tNoise.buffer = noiseBuf;
      tNoise.loop = true;
      this.thrustFilter = this.ctx.createBiquadFilter();
      this.thrustFilter.type = "bandpass";
      this.thrustFilter.frequency.value = 240;
      this.thrustFilter.Q.value = 1.4;
      this.thrustGain = this.ctx.createGain();
      this.thrustGain.gain.value = 0.0;
      this.thrustOsc = this.ctx.createOscillator();
      this.thrustOsc.type = "sawtooth";
      this.thrustOsc.frequency.value = 72;
      const tOscGain = this.ctx.createGain();
      tOscGain.gain.value = 0.25;
      this.thrustOsc.connect(tOscGain);
      tOscGain.connect(this.thrustFilter);
      tNoise.connect(this.thrustFilter);
      this.thrustFilter.connect(this.thrustGain);
      this.thrustGain.connect(this.master);
      tNoise.start();
      this.thrustOsc.start();

      // 3. Mining Plasma Laser Continuous Layer (harmonic hum + crackling ablation)
      this.laserGain = this.ctx.createGain();
      this.laserGain.gain.value = 0.0;
      this.laserOsc = this.ctx.createOscillator();
      this.laserOsc.type = "sawtooth";
      this.laserOsc.frequency.value = 148;
      const lOsc2 = this.ctx.createOscillator();
      lOsc2.type = "sine";
      lOsc2.frequency.value = 296;
      const lFilter = this.ctx.createBiquadFilter();
      lFilter.type = "bandpass";
      lFilter.frequency.value = 620;
      lFilter.Q.value = 2.2;
      this.laserOsc.connect(lFilter);
      lOsc2.connect(lFilter);
      lFilter.connect(this.laserGain);
      this.laserGain.connect(this.master);

      const lNoise = this.ctx.createBufferSource();
      lNoise.buffer = noiseBuf;
      lNoise.loop = true;
      const lNoiseF = this.ctx.createBiquadFilter();
      lNoiseF.type = "highpass";
      lNoiseF.frequency.value = 1400;
      this.laserNoiseGain = this.ctx.createGain();
      this.laserNoiseGain.gain.value = 0.0;
      lNoise.connect(lNoiseF);
      lNoiseF.connect(this.laserNoiseGain);
      this.laserNoiseGain.connect(this.master);
      this.laserOsc.start();
      lOsc2.start();
      lNoise.start();

      // 4. Warp Field Continuous Layer
      this.warpGain = this.ctx.createGain();
      this.warpGain.gain.value = 0.0;
      this.warpOsc = this.ctx.createOscillator();
      this.warpOsc.type = "sine";
      this.warpOsc.frequency.value = 120;
      this.warpOsc2 = this.ctx.createOscillator();
      this.warpOsc2.type = "triangle";
      this.warpOsc2.frequency.value = 240;
      const wFilter = this.ctx.createBiquadFilter();
      wFilter.type = "lowpass";
      wFilter.frequency.value = 900;
      this.warpOsc.connect(wFilter);
      this.warpOsc2.connect(wFilter);
      wFilter.connect(this.warpGain);
      this.warpGain.connect(this.master);
      this.warpOsc.start();
      this.warpOsc2.start();

      this.started = true;
    }

    setMuted(m) {
      this.muted = Boolean(m);
      localStorage.setItem("yorunge_muted", this.muted ? "1" : "0");
      if (this.master && this.ctx) {
        this.master.gain.setTargetAtTime(this.muted ? 0 : 0.65, this.ctx.currentTime, 0.05);
      }
    }

    toggleMute() {
      this.ensureStarted();
      this.setMuted(!this.muted);
      return !this.muted;
    }

    // Update continuous engine, mining, warp & scan sounds every frame
    updateFlight({ speedRatio, boosting, miningActive, warp, warpStage, scanning, docked, time }) {
      if (!this.started || !this.ctx || this.muted) return;
      const t = this.ctx.currentTime;

      // Keep ship completely silent when docked or stationary
      const isMoving = !docked && (speedRatio >= 0.03 || boosting || warp > 0.04);
      const bridgeTarget = isMoving ? Math.min(0.035, 0.012 + speedRatio * 0.025) : 0.0;
      this.bridgeGain.gain.setTargetAtTime(bridgeTarget, t, 0.12);

      // Impulse thruster modulation (zero when stationary/docked)
      const thrustTarget = !isMoving ? 0.0 : Math.min(0.16, speedRatio * 0.095 + (boosting ? 0.07 : 0));
      this.thrustGain.gain.setTargetAtTime(thrustTarget, t, 0.08);
      this.thrustFilter.frequency.setTargetAtTime(180 + speedRatio * 420 + (boosting ? 360 : 0), t, 0.08);
      this.thrustOsc.frequency.setTargetAtTime(64 + speedRatio * 75 + (boosting ? 55 : 0), t, 0.08);

      // Mining plasma laser modulation
      if (miningActive) {
        const wobble = Math.sin(time * 26) * 14;
        this.laserGain.gain.setTargetAtTime(0.11, t, 0.04);
        this.laserNoiseGain.gain.setTargetAtTime(0.045, t, 0.04);
        this.laserOsc.frequency.setTargetAtTime(155 + wobble, t, 0.03);
      } else {
        this.laserGain.gain.setTargetAtTime(0.0, t, 0.06);
        this.laserNoiseGain.gain.setTargetAtTime(0.0, t, 0.06);
      }

      // Warp core spool-up / transit / arrival
      if (warp > 0.04) {
        const freq = warpStage === "transit" ? 210 + Math.sin(time * 7) * 18 : 95 + warp * 240;
        this.warpGain.gain.setTargetAtTime(warpStage === "transit" ? 0.16 : 0.12 * warp, t, 0.06);
        this.warpOsc.frequency.setTargetAtTime(freq, t, 0.06);
        this.warpOsc2.frequency.setTargetAtTime(freq * 1.5, t, 0.06);
      } else {
        this.warpGain.gain.setTargetAtTime(0.0, t, 0.1);
      }

      if (warpStage !== this.lastWarpStage) {
        if (warpStage === "transit") this.playWarpBoom();
        if (warpStage === "arrival") this.playWarpArrival();
        this.lastWarpStage = warpStage;
      }

      // Periodic sci-fi scanner sweep ping while scanning
      if (scanning && time - this.lastScanTick > 0.42) {
        this.lastScanTick = time;
        this.playScanPulse();
      }
    }

    _tone(freq, endFreq, dur, type = "sine", vol = 0.14, delay = 0) {
      if (!this.started || !this.ctx || this.muted) return;
      const t = this.ctx.currentTime + delay;
      const osc = this.ctx.createOscillator();
      const g = this.ctx.createGain();
      osc.type = type;
      osc.frequency.setValueAtTime(freq, t);
      if (endFreq !== freq) {
        osc.frequency.exponentialRampToValueAtTime(Math.max(20, endFreq), t + dur);
      }
      g.gain.setValueAtTime(0.0001, t);
      g.gain.linearRampToValueAtTime(vol, t + 0.012);
      g.gain.exponentialRampToValueAtTime(0.0001, t + dur);
      osc.connect(g);
      g.connect(this.master);
      osc.start(t);
      osc.stop(t + dur + 0.02);
    }

    // Iconic LCARS Starfleet console chirp
    playLcarsClick() {
      this.ensureStarted();
      this._tone(920, 1280, 0.055, "sine", 0.09, 0);
      this._tone(1380, 1380, 0.045, "sine", 0.06, 0.045);
    }

    playSuccess() {
      this.ensureStarted();
      this._tone(587, 587, 0.09, "sine", 0.12, 0);
      this._tone(880, 880, 0.10, "sine", 0.12, 0.08);
      this._tone(1174, 1174, 0.18, "triangle", 0.11, 0.16);
    }

    playError() {
      this.ensureStarted();
      this._tone(280, 240, 0.11, "sawtooth", 0.08, 0);
      this._tone(210, 180, 0.15, "sawtooth", 0.08, 0.11);
    }

    playWarpBoom() {
      this._tone(260, 48, 0.55, "sine", 0.28, 0);
      this._tone(520, 110, 0.45, "triangle", 0.14, 0.02);
    }

    playWarpArrival() {
      this._tone(680, 220, 0.35, "sine", 0.16, 0);
      this._tone(1040, 520, 0.28, "triangle", 0.09, 0.05);
    }

    playDock() {
      this.ensureStarted();
      this._tone(420, 660, 0.28, "sine", 0.10, 0);
      this._tone(110, 58, 0.22, "triangle", 0.18, 0.25);
    }

    playUndock() {
      this.ensureStarted();
      this._tone(240, 520, 0.32, "sine", 0.11, 0);
      this._tone(480, 880, 0.25, "triangle", 0.08, 0.14);
    }

    playScanPulse() {
      this._tone(740, 1480, 0.16, "sine", 0.075, 0);
    }

    playCollision() {
      this.ensureStarted();
      this._tone(145, 42, 0.26, "sawtooth", 0.20, 0);
      this._tone(320, 120, 0.18, "sine", 0.12, 0);
    }
  }

  window.YorungeAudio = new YorungeAudio();
})();
