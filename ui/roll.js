"use strict";

// Stage 0..3 folds the skeleton, 3 is a rolling ball, 3..6 opens it.
// A wheel burst controls angular speed, not an ever-growing animation queue.
class Somersault {
  constructor(now, wheel, facing, center) {
    this.facing = facing;
    this.center = center;
    this.start = this.time = this.pulse = now;
    this.direction = wheel < 0 ? 1 : -1;
    this.stage = this.direction > 0 ? 0 : 6;
    this.phase = "fold";
    this.turns = this.offset = 0;
    this.speed = this.goal = Math.min(4, 3.2 * Math.max(1, Math.abs(wheel) / 120));
  }

  scroll(now, wheel) {
    const gap = Math.max(12, now - this.pulse);
    this.pulse = now;
    const rate = Math.abs(wheel) / 120 * 1000 / gap;
    this.goal = Math.min(5.2, 2.8 + 0.15 * rate);
    this.direction = wheel < 0 ? 1 : -1;
    if (this.phase === "open") this.phase = "fold";
  }

  sample(now) {
    // Substeps also cover a wheel tick received just before the first frame.
    while (this.time < now && this.phase !== "done") {
      const ms = Math.min(12, now - this.time);
      this.time += ms;
      const dt = ms / 1000;
      this.speed = mix(this.speed, this.goal, 1 - Math.exp(-dt * 16));
      if (this.phase === "fold") {
        const distance = 3 - this.stage;
        this.stage += Math.sign(distance)*Math.min(Math.abs(distance),dt*18.75);
        if (this.stage === 3) {
          this.stage = 3;
          this.phase = "ball";
        }
      } else if (this.phase === "ball") {
        const change = this.direction * dt * this.speed;
        const before = this.turns;
        this.turns += change;
        // Keep the rolling cat inside the pointer window during long scrolls.
        const end = this.direction > 0 ? -13 : 21;
        this.offset = mix(this.offset, end, 1 - Math.exp(-Math.abs(change) * 1.6));
        const line = this.direction > 0 ? Math.floor(before) + 1 : Math.ceil(before) - 1;
        if ((this.turns - line) * this.direction >= 0 && this.time - this.pulse > 185) {
          this.turns = line;
          this.phase = "open";
        }
      } else {
        this.stage += this.direction * dt * 18.75;
        if (this.stage >= 6 || this.stage <= 0) {
          this.stage = this.direction > 0 ? 6 : 0;
          this.phase = "done";
        }
      }
    }
    return {stage: this.stage, angle: -tau * this.turns,
      x: this.center + this.offset * this.facing, done: this.phase === "done"};
  }
}
