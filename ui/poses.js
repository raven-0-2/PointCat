"use strict";

// The floor is y=20. Positions are joint centres, in logical pixels.
// The tucked spine takes the weight before the feet leave the floor.
const rollKeys = [
  // head, chest, hip, leading foot, other front foot, rear feet, tail controls and tip
  { head:[14,-10], chest:[16,4], hips:[28,5], paw:[7,16.25], front:[16,16.25],
    rear:[32,16.25], far:[24,17], tail:[[49,5],[36,-12],[44,-16]],
    nod:0, faceScale:1, arch:0, curl:0, closed:0 },
  { head:[11,-2], chest:[15,10], hips:[29,9], paw:[4,16.25], front:[13,16.25],
    rear:[33,16.25], far:[25,17], tail:[[47,8],[43,0],[50,2]],
    nod:-0.28, faceScale:0.98, arch:1, curl:0, closed:0.24 },
  { head:[11,7.7], chest:[15,5], hips:[28,1], paw:[7,16.25], front:[16,16.25],
    rear:[35,16.25], far:[29,17], tail:[[45,-6],[46,7],[40,10]],
    nod:-1.15, faceScale:0.79, arch:6, curl:0.14, closed:1 },
  { head:[16.4,7.8], chest:[13,3], hips:[26,1], paw:[21,16.25], front:[24,14],
    rear:[29,11], far:[27,10], tail:[[34,-2],[37,13],[22,15]],
    nod:-1.93, faceScale:0.54, arch:5, curl:1, closed:1 },
  { head:[17,7], chest:[16,6], hips:[28,5], paw:[7,16.25], front:[15,16.25],
    rear:[34,16.25], far:[27,17], tail:[[43,4],[40,17],[34,16]],
    nod:-0.65, faceScale:0.85, arch:3, curl:0.22, closed:0.95 },
  { head:[12,0], chest:[14,10], hips:[28,9], paw:[5,16.25], front:[14,16.25],
    rear:[34,16.25], far:[25,17], tail:[[42,10],[40,1],[46,-3]],
    nod:-0.17, faceScale:1, arch:0.5, curl:0, closed:0.25 },
];

function rollPose(stage) {
  const i = Math.min(5, Math.floor(stage));
  const t = ease(stage - i);
  const a = rollKeys[i], b = rollKeys[(i + 1) % 6];
  const p = {};
  for (const key of ["head","chest","hips","paw","front","rear","far"]) {
    p[key] = pt(a[key], b[key], t);
  }
  for (const key of ["nod","faceScale","arch","curl","closed"]) p[key] = mix(a[key], b[key], t);
  p.tail = [p.hips, ...a.tail.map((q,j) => pt(q, b.tail[j], t))];
  return p;
}

// Only the fully curled pose rolls. The ball contacts the floor at y=20.
function drawRollPose(stage, radians) {
  const p = rollPose(stage);
  ctx.save();
  if (stage === 3) {
    ctx.translate(20, 4);
    if (outline) oval(0,0,16+strokeWidth*.75,16+strokeWidth*.75,white);
    ctx.beginPath();
    ctx.arc(0,0,16,0,tau);
    ctx.clip();
    ctx.rotate(radians);
    ctx.translate(-20, -4);
  }
  cat(p);
  ctx.restore();
}

