"use strict";

const hex = value => "#" + value.toString(16).padStart(6, "0");
function ballStyle(color, design) {
  const luminance = (color >> 16) * .299 + ((color >> 8) & 255) * .587 + (color & 255) * .114;
  return { fill: hex(color), detail: luminance > 145 ? "#191722" : "#fffdf5", design };
}
let pointerBall = ballStyle(0x101016, 0), dragBall = ballStyle(0xed7651, 4);
let toyPreviewUntil = 0, ballSpin = 0;

// Draw in units of one ball radius. Keep the rim legible even for white on
// white or black on black. An outline change on the cat never hides the target.
function drawBall(x, y, radius, style, angle) {
  const {fill, detail, design} = style;
  ctx.save();
  ctx.translate(x, y);
  ctx.rotate(angle);
  ctx.scale(radius, radius);
  const rim = Math.max(0.14, 1 / radius);
  oval(0, 0, 1 + rim, 1 + rim, detail);
  oval(0, 0, 1, 1, fill);
  ctx.clip();
  switch (design) {
    case 1: // bullseye
      oval(0,0,.68,.68,detail);
      oval(0,0,.44,.44,fill);
      oval(0,0,.21,.21,detail);
      break;
    case 2: // star
      ctx.beginPath();
      for (let i=0; i<10; i++) {
        const r = i % 2 ? .38 : .87;
        ctx.lineTo(Math.sin(i * Math.PI / 5) * r, -Math.cos(i * Math.PI / 5) * r);
      }
      ctx.fillStyle = detail;
      ctx.fill();
      break;
    case 3: // curved bands
      ctx.rotate(-.63);
      for (const offset of [-.37,.37]) {
        line([[-1,offset-.25],[-.4,offset+.09],[.4,offset+.09],[1,offset-.25]], .29, detail);
      }
      break;
    case 4: // winding thread
      ctx.rotate(.48);
      ctx.globalAlpha = .69;
      for (const off of [-.64,-.21,.22,.65]) {
        line([[-1,off-.23],[-.48,off+.2],[.48,off+.2],[1,off-.23]],.14,detail);
      }
      const wrap = [[-.43,1],[.23,.47],[.28,-.33],[.4,-1]];
      ctx.globalAlpha = 1;
      line(wrap,.54,fill);
      line(wrap,.22,detail);
      break;
  }
  ctx.restore();
}

function markerStyle(){return tuning.pointer?pointerBall:{...pointerBall,design:0}}
function ballRadius() {
  return tuning.pointer ? (pointerBall.design===0 ? 4.35 : 5.65)*tuning.ballSize/100 : 2.25;
}

function hotspot() {
  drawBall(0, 0, ballRadius()*(tuning.pointer?1:1/size), markerStyle(), ballSpin);
}

function drawToy(p, now) {
  const anchor = p.hips;
  const dx = -p.side * 40;
  const dy = 11 - p.depth * 35;
  const slack = 9 + Math.sin(yarnAngle * .45) * 3;
  const cord = [anchor, [mix(anchor[0],dx,.36),dy+slack],
    [mix(anchor[0],dx,.64),dy-slack*.36], [dx,dy]];
  line(cord, 2.7, dragBall.detail);
  line(cord, 1.45, dragBall.fill);
  const spin = dragging ? yarnAngle : (now - toyPreviewUntil) / 320;
  drawBall(dx, dy, 8.6*tuning.toySize/100, dragBall, spin);
}
