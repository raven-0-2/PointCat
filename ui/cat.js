"use strict";

const canvas = document.querySelector("canvas");
let ctx = canvas.getContext("2d", { alpha: true });
const preview = canvas.hasAttribute?.("data-preview") === true;
let yellow = "#ffda38", white = "#fffefa", strokeWidth = 2.4;
const normal = {
  eye:0xffda38,edge:0xfffefa,width:24,mark:null,ballSize:100,toySize:100,pointer:true,toy:true,
  pace:100,rushing:100,smooth:58,turning:70,gap:40,anim:100,sensitivity:55,
  sitTime:3,lieTime:10,sleepTime:30,awaySpeed:100,returnSpeed:100,
  effects:Array(17).fill(true),bubble:true,reduced:false,performance:false
};
let tuning=normal;
const fx=i=>tuning.effects[i];
const rate=()=>tuning.anim/100;
const elapsed=(now,start)=>(now-start)*rate();
function stripeFor(color){
  const rgb=[color>>16,(color>>8)&255,color&255];
  const dark=rgb[0]*.3+rgb[1]*.59+rgb[2]*.11<79;
  return hex(rgb.reduce((v,c)=>(v<<8)+Math.round(dark?64+c*.72:c*.56),0));
}
let ink = "#101016", size = 1, outline = true;
let stripes = false, marking = "#514e5d", popup = false, parked = false, needsPaint = false;
const tau = Math.PI * 2;
const clamp = x => Math.max(0, Math.min(1, x));
function ease(x) { x = clamp(x); return x * x * (3 - 2 * x); }
const mix = (a, b, t) => a + (b - a) * t;
const pt = (a, b, t) => [mix(a[0], b[0], t), mix(a[1], b[1], t)];

function bubblePath(x,y,w,h,r) {
  if(ctx.roundRect){ctx.roundRect(x,y,w,h,r);return;}
  ctx.moveTo(x+r,y);
  ctx.arcTo(x+w,y,x+w,y+h,r);
  ctx.arcTo(x+w,y+h,x,y+h,r);
  ctx.arcTo(x,y+h,x,y,r);
  ctx.arcTo(x,y,x+w,y,r);
  ctx.closePath();
}

function oval(x, y, w, h, color) {
  ctx.beginPath();
  ctx.ellipse(x, y, w, h, 0, 0, tau);
  ctx.fillStyle = color;
  ctx.fill();
}

function line(points, width, color) {
  ctx.beginPath();
  ctx.moveTo(...points[0]);
  if (points.length === 4) ctx.bezierCurveTo(...points[1], ...points[2], ...points[3]);
  else for (const p of points.slice(1)) ctx.lineTo(...p);
  ctx.strokeStyle = color;
  ctx.lineWidth = width;
  ctx.stroke();
}

let active = performance.now(), lastFrame = active, speed = 0, step = 0;
let facing = 1, loading = false;
let timer, frame, suspended = false;
function cancelDraw() {
  clearTimeout(timer);
  if (frame != null) cancelAnimationFrame(frame);
  frame = null;
}
window.suspendOverlay = () => {
  suspended = true;
  dragging = false;
  cancelDraw();
};
let meowAt = -Infinity, wakeAt = -Infinity, busyAt = -Infinity, wakeDistance = 0;
// The native window travels in global coordinates. These offsets are local
// to its centre, so starting/stopping a trip preserves the last drawn pose.
let tripMotion = null;
let lastBody = [follower.x, follower.y];
window.popupMode = (covered, corner = false, traveling = false) => {
  // A queued animation frame can be stranded when WebView2 is hidden.
  // Require a new frame each time the controller shows the overlay.
  cancelDraw();
  suspended = false;
  const now = performance.now();
  if (covered !== popup) {
    popup = covered;
    if (covered) {
      ctx.resetTransform();
      ctx.clearRect(0, 0, canvas.width, canvas.height);
      dragging = loading = hard = false;
      tumble = null;
      swatAt = wakeAt = shakeAt = -Infinity;
      strokes.length = 0;
    }
  }
  if (corner || parked) {
    const returning = tripMotion?.returning;
    tripMotion = null;
    parked = corner;
    active = now;
    travelX = travelY = deltaX = deltaY = pivot = pivotLift = trail = pending = 0;
    movedAt = wakeAt = shakeAt = swatAt = -Infinity;
    dragging = loading = hard = false;
    strokes.length = 0;
    tumble = null;
    if (traveling) {
      // Capture before reorienting. This also handles reversing mid-walk.
      [follower.x, follower.y] = lastBody;
    } else if (parked) {
      active = now - tuning.sitTime*1000;
      aim = -.86;
      facing = 1;
      follower.x = 0;
      follower.y = -20;
      speed = gait = 0;
    } else if (returning) {
      [follower.x, follower.y] = chaseOffset(yaw);
      movedAt = now - 80;
      speed = 0;
    } else {
      yaw = aim = gaze = tailYaw = -.86;
      follower.x = 21;
      follower.y = -30;
      speed = gait = 0;
    }
  }
  needsPaint = !covered && !parked;
  requestDraw();
};

window.trip = (angle, running, blend, returning=running) => {
  if (!parked) return;
  if (!tripMotion || tripMotion.returning !== returning || tripMotion.running !== running) {
    tripMotion = { running, returning, from: lastBody };
    yaw = gaze = tailYaw = angle;
  }
  aim = angle;
  if (Math.abs(arc(yaw,aim)) > 1.65) yaw = gaze = tailYaw = aim;
  facing = Math.sin(angle) > 0 ? -1 : 1;
  const to = returning ? chaseOffset(angle) : [0,-20];
  [follower.x, follower.y] = pt(tripMotion.from, to, ease(blend));
  active = performance.now();
  requestDraw();
};

// The desktop is never read. Render just our skeleton and ball onto a small
// transparent bitmap, with the exact same hotspot in every frame.
let nativeContext, sending = false, ballDpi = 96;
window.markerDpi = dpi => {
  ballDpi = dpi;
  sendNative(null, true);
};
function sendNative(pose, standalone = false) {
  if (window.pointcatDesktop) return;
  if (typeof OffscreenCanvas === "undefined" || (pose && sending)) return;
  const original = ctx;
  try {
    nativeContext ??= new OffscreenCanvas(64,64).getContext("2d",{willReadFrequently:true});
    ctx = nativeContext;
    ctx.resetTransform();
    ctx.clearRect(0,0,64,64);
    ctx.lineJoin = ctx.lineCap = "round";
    if (pose) {
      ctx.save();
      ctx.translate(30 + 3*pose.side, 30 + 2*pose.depth);
      const k = .87 - .14*pose.run;
      ctx.scale(k,k);
      groundShadow(11+8*Math.abs(pose.side), 3.4, .15);
      drawKitten(pose);
      ctx.restore();
    }
    const radius = ballRadius()*(tuning.pointer?size:1);
    if (standalone) {
      ctx.save();
      ctx.translate(32.5,32.5);
      const scale = Math.min(ballDpi/96, 30/(radius+1.2));
      ctx.scale(scale,scale);
      drawBall(0,0,radius,markerStyle(),0);
      ctx.restore();
    } else drawBall(54.5,54.5,Math.min(8,radius),markerStyle(),pose ? ballSpin : 0);
    const data = ctx.getImageData(0,0,64,64).data;
    const cmd = standalone ? "ball_art" : pose ? "popup_art" : "marker_art";
    const sent = window.__TAURI__.core.invoke(cmd, data.buffer);
    if (pose) {
      sending = true;
      sent.catch(()=>{}).finally(()=>{ sending = false; });
    } else sent.catch(()=>{});
  } finally {
    ctx = original;
  }
}

// Tick from Rust even if the shell has covered the entire WebView.
window.popupFrame = () => {
  if (!popup) return;
  const now = performance.now();
  follow(Math.max(0,Math.min(.07,(now-lastFrame)/1000)), now);
  lastFrame = now;
  sendNative(skeleton(now));
};
window.configureCat = (percent, color, border = true, pointerColor = 0x101016,
    pointerDesign = 0, toyColor = 0xed7651, toyDesign = 4, striped = false, studio = {}) => {
  tuning={...normal,...studio};
  yellow=hex(tuning.eye);white=hex(tuning.edge);strokeWidth=tuning.width/10;
  if(!fx(10)||!tuning.toy){dragging=false;toyPreviewUntil=0;}
  if(!fx(15)||tuning.reduced)loading=false;
  if(tuning.reduced || !fx(hard?14:13))shakeAt=-Infinity;
  if(!fx(16))meowAt=-Infinity;
  if(!fx(6))wakeAt=-Infinity;
  if(tuning.reduced || (tumble && !fx(tumble.direction===1?11:12)))tumble=null;
  if (dragBall.fill !== hex(toyColor) || dragBall.design !== toyDesign) {
    toyPreviewUntil = performance.now() + 1500;
  }
  pointerBall = ballStyle(pointerColor, pointerDesign);
  dragBall = ballStyle(toyColor, toyDesign);
  outline = border;
  size = percent / 100;
  ink = hex(color);
  stripes = striped;
  marking = tuning.mark==null ? stripeFor(color) : hex(tuning.mark);
  if(preview)return;
  sendNative(null);
  window.markerDpi(ballDpi);
  sendNative(skeleton(performance.now()));
  requestDraw();
};
window.meow = () => {
  if(!fx(16))return;
  wakeAt = -Infinity;
  meowAt = active = performance.now();
  requestDraw();
};
let paws = 0, swatAt = -Infinity, dragging = false, yarnAngle = 0;
let tumble = null;
let shakeAt = -Infinity, hard = false;
const strokes = [];
function detectShake(dx, dy, now) {
  // Count back-and-forth strokes, ignoring jitter and single fast sweeps.
  if (hard && now - shakeAt < 2300) return;
  while (strokes.length && now - strokes[0].time > 600) strokes.shift();
  if(tuning.reduced)return;
  const sensitivity=2**((tuning.sensitivity-55)/45);
  dx*=sensitivity;dy*=sensitivity;
  const d = Math.abs(dx) >= Math.abs(dy) ? dx : dy;
  const axis = Math.abs(dx) >= Math.abs(dy) ? 0 : 1;
  if (Math.abs(d) < 2) return;
  let last = strokes.at(-1);
  if (last && last.axis !== axis) {
    if (Math.abs(d) < 9) return;
    strokes.length = 0;
    last = null;
  }
  if (last && Math.sign(last.d) === Math.sign(d)) last.d += d;
  else if (last && Math.abs(last.d) < 9) { last.d = d; last.time = now; }
  else strokes.push({d, time: now, axis});
  const recent = strokes.slice(-4);
  if (recent.length < 4 || recent.some(s => Math.abs(s.d) < 9)) return;
  const distance = recent.reduce((sum, s) => sum + Math.abs(s.d), 0);
  const strong = distance > 230 && distance / Math.max(1, now - recent[0].time) > 0.72;
  if (fx(strong?14:13) && (strong || now - shakeAt > 550)) {
    shakeAt = now;
    hard = strong;
    if (strong) strokes.length = 0;
  }
}

window.react = (mask, drag, wheel) => {
  if (parked) return;
  const now = performance.now();
  active = now;
  wakeAt = -Infinity;
  dragging = drag && tuning.toy && fx(10);
  if(mask&&!fx(mask+6))mask=0;
  if(wheel&&(tuning.reduced||!fx(wheel<0?11:12)))wheel=0;
  if (mask) { paws = mask; swatAt = now; }
  if (wheel) {
    if (tumble) tumble.scroll(now, wheel);
    else {
      tumble = new Somersault(now, wheel, facing, facing * 32);
      shakeAt = -Infinity;
      strokes.length = 0;
    }
  }
  requestDraw();
};

window.motion = (dx, dy, velocity, busy) => {
  if (parked) return;
  const now = performance.now();
  const distance = Math.hypot(dx, dy);
  busy=busy&&fx(15)&&!tuning.reduced;
  if (distance && fx(6) && now-active >= tuning.lieTime*1000 && !dragging && !loading) {
    wakeAt = now;
    wakeDistance = 0;
  }
  if (now-wakeAt < 2800) wakeDistance += distance/size;
  if (busy && !loading) busyAt = now;
  if (busy) wakeAt = -Infinity;
  const signed = distance * (Math.abs(dx)>Math.abs(dy) ? Math.sign(dx) : Math.sign(dy));
  ballSpin = (ballSpin + signed/6) % tau;
  if (dragging) yarnAngle = (yarnAngle + signed/9) % tau;
  else if (!tumble && !popup) detectShake(dx,dy,now);
  aimAt(dx,dy,velocity,now);
  if (Math.abs(dx)>1 && Math.abs(dx)>Math.abs(dy)*.2) facing = dx<0 ? 1 : -1;
  loading = busy;
  active = now;
  requestDraw();
};

// Somersault keyframes use a local side view centred on x=20.
function cat(p) {
  // Two passes keep the white border outside the silhouette at every joint.
  for (const edge of outline ? [strokeWidth*1.5, 0] : [0]) {
    const color = edge ? white : ink;
    if (p.curl) oval(20, 4, p.curl * 16 + edge / 2, p.curl * 16 + edge / 2, color);
    drawTail(p.tail,edge,color);
    line([p.hips, p.far], 6 + edge, color);
    line([p.hips, p.rear], 7.5 + edge, color);
    line([p.chest, p.front], 7.5 + edge, color);
    const spine = p.arch ? [p.chest, [p.chest[0],p.chest[1]-p.arch],
      [p.hips[0],p.hips[1]-p.arch], p.hips] : [p.chest,p.hips];
    line(spine, 18 + edge, color);
    line([p.chest, p.paw], 7 + edge, color);
    line([p.chest, p.head], 12 + edge, color);
    if (stripes && !edge) drawFlank(p.hips,p.chest);
    drawHead({...p, view:mix(-1.15,-.1,p.curl)},edge,color);
  }
  if (p.curl > 0.3) {
    ctx.save();
    ctx.globalAlpha = ease((p.curl - 0.3) / 0.7);
    line([[20,-8],[35,-10],[36,13],[22,16]], 5.3, "#ffffff48");
    line([[20,-8],[35,-10],[36,13],[22,16]], 3.6, ink);
    oval(23,10,3.7,3.4,"#ffffff38");
    oval(23,10,2.8,2.6,ink);
    oval(23,10,1.35,1.15,"#f8a5a1");
    ctx.restore();
  }
}

function transformPose(p, now) {
  const age = elapsed(now,shakeAt);
  let angle = 0;
  if (hard && age < 2550) {
    ctx.translate(0, -11 * Math.sin(Math.PI * ease(age/780)) + 5*p.fall);
    angle += p.fall * .18;
  } else if (!hard && age < 620) {
    angle += Math.sin(age / 33) * (1 - age / 620) * 0.42;
  }
  if (p.purr) ctx.translate(Math.sin(now*.073)*p.purr*.65,0);
  ctx.rotate(angle);
  ctx.scale(1 + p.fall * 0.08, 1 - p.fall * 0.23);
}

function label(text, x, y, fontSize) {
  ctx.font = "bold " + fontSize + "px Segoe UI, sans-serif";
  ctx.strokeStyle = white;
  ctx.lineWidth = 2.6;
  ctx.fillStyle = "#191921";
  ctx.strokeText(text, x, y);
  ctx.fillText(text, x, y);
}

function draw(now) {
  frame = null;
  const dt = Math.max(0, Math.min(0.06, (now - lastFrame) / 1000));
  lastFrame = now;
  follow(dt, now);
  const p = skeleton(now);
  const dpr = window.devicePixelRatio;
  const w = Math.round(innerWidth * dpr), h = Math.round(innerHeight * dpr);
  if (canvas.width !== w || canvas.height !== h) {
    canvas.width = w;
    canvas.height = h;
  }
  ctx.resetTransform();
  ctx.clearRect(0, 0, w, h);
  if (popup) return;
  ctx.setTransform(dpr, 0, 0, dpr, w / 2 + 0.5, h / 2 + 0.5);
  ctx.lineJoin = ctx.lineCap = "round";
  ctx.save();
  ctx.scale(size, size);
  const rolling = tumble?.sample(now);
  lastBody = rolling ? [rolling.x,-24] : [follower.x,follower.y];
  const [cx, cy] = lastBody;
  const side = tumble?.facing ?? facing;
  ctx.translate(cx, cy);
  ctx.save();
  if (rolling) {
    groundShadow(18 - 6 * ease(rolling.stage / 3) * ease((6 - rolling.stage) / 3), 3, .15);
    ctx.scale(side,1);
    ctx.translate(-20,0);
    drawRollPose(rolling.stage, rolling.angle);
    if (rolling.done) {
      yaw = aim = gaze = tailYaw = -side * Math.PI/2;
      follower.x = rolling.x;
      follower.y = -24;
      pivot = pivotLift = trail = pending = 0;
      tumble = null;
      active = now;
      speed = gait = 0;
    }
  } else {
    groundShadow(10 + 10*Math.abs(p.side) + p.lie*4, 3.6 + Math.abs(p.depth)*2, .18 - p.lift*.022);
    if (!parked && fx(10) && tuning.toy && (dragging || now < toyPreviewUntil)) drawToy(p, now);
    transformPose(p, now);
    drawKitten(p);
  }
  ctx.restore();
  if (p.fall > 0.45) label("✦  ✧", -12+Math.cos(now/150)*4, -11, 12);
  if (p.purr > .1) {
    ctx.save();
    ctx.globalAlpha=p.purr;
    ctx.fillStyle="#f18b67";
    ctx.font="bold 11px Segoe UI";
    ctx.fillText("♥",p.head[0]-5,p.head[1]-20+Math.sin(now/145)*2);
    ctx.restore();
  }
  const age = elapsed(now,meowAt);
  if (tuning.bubble && age < 1250) {
    ctx.save();
    ctx.translate(-6 * side, -45 - ease(age / 200) * 3);
    ctx.globalAlpha = 1 - ease((age - 920) / 330);
    const pop = 0.78 + 0.22 * ease(age / 100);
    ctx.scale(pop, pop);
    ctx.beginPath();
    bubblePath(-27, -11, 54, 21, 9);
    ctx.fillStyle = "#fffefa";
    ctx.strokeStyle = "#181620";
    ctx.lineWidth = 2.5;
    ctx.stroke();
    ctx.fill();
    ctx.fill(new Path2D("M-5 8 L-4 15 L3 8 Z"));
    ctx.textAlign = "center";
    label("MEOW!", 0, 4, 12);
    ctx.restore();
  }
  if (p.sleep > 0.5) {
    const rise = (now % 2400) / 2400;
    ctx.globalAlpha = Math.sin(rise * Math.PI);
    label("z", -6 * side - 3, -14 - rise * 8, 10);
    label("Z", side - 4, -20 - rise * 9, 13);
  }
  ctx.restore();
  if (!parked) hotspot();
  if (needsPaint) {
    needsPaint = false;
    heartbeat();
  }
  const transitioning = (p.sit > 0 && p.sit < 1) || (p.lie > 0 && p.lie < 1) ||
    (p.sleep > 0 && p.sleep < 1);
  const fast = loading || now < toyPreviewUntil || age < 1260 || p.idle < 210 || transitioning || elapsed(now,swatAt) < 530 ||
    !!rolling || p.walk > 0.04 || Math.abs(arc(yaw, aim)) > .01 || elapsed(now,shakeAt) < 2600 ||
    p.stretch>0 || p.waking;
  if (fast) requestDraw();
  else timer = setTimeout(requestDraw, tuning.performance ? 350 : p.sleep ? 205 : 95);
}

function requestDraw() {
  if (suspended || popup || preview) return;
  clearTimeout(timer);
  if(tuning.performance && frame==null && performance.now()-lastFrame<23){
    timer=setTimeout(()=>{ if(!popup&&frame==null)frame=requestAnimationFrame(draw); },20);
    return;
  }
  if (frame == null) frame = requestAnimationFrame(draw);
}

function heartbeat() {
  // A GTK WebView may not have a size until it is mapped. Signal readiness
  // with a visible Windows/X11 cursor, then confirm the first actual paint.
  if (window.pointcatDesktop && (!canvas.width || !canvas.height)) {
    window.__TAURI__.core.invoke("painted", {visible:false}).catch(()=>{});
    return;
  }
  if (canvas.width && canvas.height && !ctx.isContextLost?.() &&
      (suspended || document.hidden || performance.now() - lastFrame < 1400)) {
    const visible = !suspended && !popup && !parked && !needsPaint && !document.hidden;
    window.__TAURI__.core.invoke("painted", {visible}).catch(() => {});
  }
}
if(!preview){
  window.addEventListener("resize", requestDraw);
  window.addEventListener("visibilitychange", () => {
    if (!document.hidden && !popup && !suspended) {
      cancelDraw();
      needsPaint = !parked;
      requestDraw();
    }
  });
  draw(performance.now());
  heartbeat();
  setInterval(heartbeat, 450);
}
