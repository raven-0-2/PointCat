// Drive the real renderer with a deterministic clock, without touching the desktop.
const vm = require("node:vm");
const fs = require("node:fs");
const assert = require("node:assert/strict");
let now = 0;
const labels = [];
const ctx = new Proxy({
  fillText: text => labels.push(text),
}, { get: (obj, k) => obj[k] ?? ((...args) => {
  for (const n of args) if (typeof n === "number") assert(Number.isFinite(n), String(k));
}) });
const sandbox = vm.createContext({
  performance: { now: () => now },
  document: { querySelector: () => ({getContext: () => ctx}) },
  Path2D: class {}, window: {
    addEventListener() {}, devicePixelRatio: 1.25,
    __TAURI__: {core: {invoke: () => Promise.resolve()}},
  },
  innerWidth: 256, innerHeight: 256,
  requestAnimationFrame() {return 1}, cancelAnimationFrame() {}, clearTimeout() {}, setTimeout() {}, setInterval() {}
});
const run = js => vm.runInContext(js, sandbox);
for (const script of ["poses","roll","balls","kitten","cat"]) {
  run(fs.readFileSync(__dirname + "/../ui/" + script + ".js", "utf8"));
}
function at(t) {
  now = t;
  labels.length = 0;
  return run("draw(performance.now()); skeleton(performance.now())");
}
assert.equal(at(2999).sit, 0);
assert.equal(at(3401).sit, 1);
assert.equal(at(9999).lie, 0);
assert.equal(at(10600).lie, 1);
assert.equal(at(29999).sleep, 0);
assert.equal(at(30600).sleep, 1);
assert(labels.includes("Z"));
sandbox.window.motion(15, 0, 185, false);
assert.equal(at(30620).sleep, 0);
assert.equal(run("facing"), -1);
const walk = at(30640);
assert(walk.walk > 0);
sandbox.window.motion(-22, 10, 3100, false);
assert(at(30660).run > walk.run);
assert.equal(run("facing"), 1);
sandbox.window.motion(0, 0, 0, true);
assert.equal(at(62661).walk, 1);
assert.equal(at(62662).sleep, 0);
sandbox.window.motion(0, 0, 0, false);
console.log("Idle timing, wake, gait, direction and busy cursor passed.");
for (const mask of [1,2,3]) {
  sandbox.window.react(mask, false, 0);
  const duration = mask===3 ? 520 : 420;
  const windup = at(now + duration*.21);
  assert(windup.windup>.95 && windup.swat===0);
  const p = at(now + duration*.20);
  for (const leg of p.legs) {
    const pawBit = leg.sign < 0 ? 1 : 2;
    assert.equal(leg.striking>.9, leg.fore && !!(mask & pawBit));
  }
}
sandbox.window.react(0, true, 0);
assert.equal(at(now + 31000).sleep, 0);
sandbox.window.react(0, false, -120);
at(now + 85);
assert(run("tumble.stage > 1 && tumble.stage < 2 && tumble.turns === 0"));
at(now + 225);
assert(run("tumble.stage === 3 && tumble.turns > 0 && tumble.offset < 0"));
at(now + 820);
assert.equal(run("tumble"), null);
sandbox.window.react(0, false, 120);
at(now + 85);
assert(run("tumble.stage > 4 && tumble.stage < 5"));
at(now + 225);
assert(run("tumble.stage === 3 && tumble.turns < 0 && tumble.offset > 0"));
for (let i=0;i<22;i++) {
  sandbox.window.react(0, false, 120);
  at(now + 55);
  assert(run("tumble.phase === 'ball' && tumble.stage === 3"));
}
assert(run("tumble.speed > 4"));
at(now + 1100);
assert.equal(run("tumble"), null);
for (let i=0;i<=600;i++) {
  const p=run("rollPose(" + i / 100 + ")");
  assert.equal(p.paw[1]+3.75,20);
}
console.log("Forward, backward, sustained scrolling, landing and planted foot passed.");
for (const d of [18, -18, 18, -18]) {
  at(now + 80);
  sandbox.window.motion(d, 0, 220, false);
}
assert(run("!hard && shakeAt === performance.now()"));
for (const d of [95, -95, 95, -95]) {
  at(now + 65);
  sandbox.window.motion(d, 0, 1400, false);
}
assert(run("hard"));
assert(at(now + 1100).fall > .8);
assert.equal(at(now + 1500).fall, 0);
console.log("Paws, yarn, roll, wobble, spin and recovery passed.");
sandbox.window.configureCat(140, 0x0040ff);
assert.equal(run("outline"), true);
sandbox.window.configureCat(140,0x0040ff,false);
assert.equal(run("outline"), false);
assert.equal(run("ink"), "#0040ff");
assert.equal(run("size"), 1.4);
sandbox.window.meow();
at(now + 120);
assert(labels.includes("MEOW!"));
at(now + 1300);
assert(!labels.includes("MEOW!"));
console.log("Colour, size and volume bubble passed.");
const move=(dx,dy,speed,frames=45)=>{
  let pose;
  for(let i=0;i<frames;i++){
    sandbox.window.motion(dx,dy,speed,false);
    pose=at(now+16);
  }
  return pose;
};
assert(move(0,6,350).depth>.98);
const side=move(6,0,350);
assert(side.side>.98 && side.head[0]>side.hips[0]);
const away=move(0,-6,350);
assert(away.depth<-.98 && run("follower.y")>29);
const left=move(-6,0,350);
assert(left.side<-.98 && left.head[0]<left.hips[0]);
assert(move(-18,0,1200).run>.9);
const lag=run("follower.x");
for(let i=0;i<30;i++) at(now+16);
assert(run("follower.x")<lag && Math.abs(run("follower.x")-26)<.5);
assert(run("gait")<.02);
console.log("Directional turns, sprint and catch-up passed.");
for(let i=0; i<5; i++) {
  sandbox.window.configureCat(100,0x101016,false,0x00abcd,i,0xf0841a,4-i);
  sandbox.window.react(0,true,0);
  move(4,3,250,6);
  assert.equal(run("pointerBall.design"),i);
  assert.equal(run("pointerBall.fill"),"#00abcd");
  assert.equal(run("dragBall.design"),4-i);
  assert.equal(run("dragBall.fill"),"#f0841a");
}
console.log("Independent pointer and toy colours and all five designs passed.");
sandbox.window.react(0,false,0);

// Measure the actual screen position of all four paws, including movement
// of the native window. A grounded paw must stay put as the body passes.
let contacts = 0, maxSlip = 0;
for (const percent of [75,100,140]) {
  sandbox.window.configureCat(percent,0x101016);
  const scale = percent/100;
  for (const direction of [-1,1]) {
    const dx = direction * scale;
    move(dx,0,Math.abs(dx)*62.5,140);
    const prior = new Map(), planted = new Set(), lifted = new Set();
    for (let i=0; i<78; i++) {
      const p=move(dx,0,Math.abs(dx)*62.5,1);
      const x=i*dx + scale*run("follower.x");
      assert(p.side*direction>.999 && p.run===0);
      for (const leg of p.legs) {
        const id = leg.sign * (leg.fore ? 1 : 2);
        const ground = 20-3.45-leg.sign*4*direction*.28;
        const contact = Math.abs(leg.foot[1]-ground)<1e-7;
        const screen = x + scale*leg.foot[0];
        const prev = prior.get(id);
        if (contact && prev?.contact) {
          maxSlip=Math.max(maxSlip,Math.abs(screen-prev.screen));
          contacts++;
          planted.add(id);
        }
        if (leg.foot[1]<ground-2 && prev && (leg.foot[0]-prev.local)*direction > .5) {
          lifted.add(id);
        }
        prior.set(id,{screen,local:leg.foot[0],contact});
      }
    }
    assert.equal(planted.size,4);
    assert.equal(lifted.size,4);
  }
}
assert(maxSlip < .001, "Planted paw slipped by " + maxSlip);
console.log(contacts, "planted paw samples across sizes and directions, maximum slip", maxSlip.toFixed(4));

// No backpedalling when the ball passes under the kitten. Check the
// world-space body position as well as which way the face is looking.
sandbox.window.configureCat(100,0x101016);
move(2,0,125,80);
let lastX=run("follower.x");
for (let i=0; i<45; i++) {
  const p=move(-2,0,125,1);
  const x=run("follower.x");
  assert(x-lastX<=2.001);
  if (Math.abs(x)>4) assert(Math.sin(p.view)*x < 0);
  lastX=x;
}
const flipped = move(75,0,3500,1);
assert(flipped.side>.95 && Math.sin(flipped.view)>.95);
for (let i=0;i<18;i++) at(now+16);
const stopped=run("step");
at(now+96);
assert.equal(run("step"),stopped);
assert.equal(run("gait"),0);
console.log("Slow turn, fast reversal and stationary paws passed.");

for (const [dx,dy] of [[.48,.64],[-.48,.64],[.48,-.64],[-.48,-.64],[0,.64],[0,-.64]]) {
  const speed=Math.hypot(dx,dy)/.016;
  move(dx,dy,speed,200);
  let contacts=0, prev=new Map();
  for(let i=0;i<90;i++) {
    const p=move(dx,dy,speed,1);
    const pos=run("[follower.x,follower.y]");
    for (const leg of p.legs) {
      const id=leg.sign*(leg.fore ? 1 : 2);
      const x=pos[0]+i*dx+leg.foot[0], y=pos[1]+i*dy+leg.foot[1];
      const grounded=leg.rise===0;
      const old=prev.get(id);
      if (grounded && old?.grounded) {
        assert(Math.hypot(x-old.x,y-old.y)<.001);
        contacts++;
      }
      prev.set(id,{x,y,grounded});
    }
  }
  assert(contacts > 80);
}
console.log("Diagonal, front and rear foot placement passed.");

// The same one-second walk should cover the same number of strides
// regardless of the animation frame rate.
for (const hz of [30,60,120,144]) {
  const tick=()=>{
    sandbox.window.motion(65/hz,0,65,false);
    at(now+1000/hz);
  };
  for(let i=0;i<2*hz;i++) tick();
  let angle=run("step"), turns=0;
  for(let i=0;i<hz;i++) {
    tick();
    const next=run("step");
    turns+=((next-angle)/(2*Math.PI)+1)%1;
    angle=next;
  }
  assert(Math.abs(turns-2.5)<.001, hz+" Hz walk drifted to "+turns+" strides");
}
console.log("Walk timing at 30, 60, 120 and 144 Hz passed.");

// Keep the normal and striped silhouettes valid between gestures, including
// the initial state where all gesture timestamps are negative infinity.
run("shakeAt=meowAt=swatAt=wakeAt=-Infinity; hard=false");
for (const colour of [0x101016,0xea8430,0xfafafa,0x0067cc]) {
  sandbox.window.configureCat(100,colour,false,0x101016,2,0xed7651,4,true);
  assert(run("stripes && !outline && marking!==ink"));
  const pose=at(now+120);
  for (const part of [pose.head,pose.chest,pose.hips,...pose.tail,...pose.legs.map(l=>l.foot)]) {
    assert(part.every(Number.isFinite));
  }
}
const idleStart=run("active");
const stretch=at(idleStart+6600);
assert(stretch.stretch>.95 && stretch.hips[1]<stretch.chest[1]);
assert.equal(at(idleStart+9000).sit,1);
assert.equal(at(idleStart+31000).sleep,1);
sandbox.window.motion(1,0,20,false);
assert(at(now+20).waking);
assert(at(now+1250).stretch>.9);
sandbox.window.motion(60,0,1300,false);
assert(!at(now+16).waking);
sandbox.window.motion(0,0,0,true);
const hunting=at(now+250);
assert(hunting.chase>.9 && hunting.walk>.9);
assert(at(now+2000).sit>.99);
sandbox.window.motion(0,0,0,false);
run("shakeAt=performance.now();hard=false");
assert(at(now+600).purr>.95 && labels.includes("♥"));
assert.equal(at(now+2200).purr,0);
sandbox.window.meow();
assert(at(now+350).meow>.9);
sandbox.window.react(0,false,-120);
for (let i=0;i<34;i++) at(now+20);
assert.equal(run("tumble"),null);
sandbox.window.popupMode(true);
at(now+50);
assert.equal(labels.length,0);
sandbox.window.popupMode(false);
at(now+20);
assert(!run("popup"));
console.log("Tabby colours, stretch, wake interruption, loading, purring, meow and popup mode passed.");

const originalHotspot = run("hotspot");
let balls = 0;
sandbox.countMarker = () => balls++;
run("hotspot = countMarker");
const startingOffset = run("lastBody.slice()");
sandbox.window.popupMode(false,true,true);
sandbox.window.trip(1.3,false,0);
at(now+16);
assert.deepEqual(run("lastBody"),startingOffset);
const feet = new Set();
for (let i = 1; i <= 30; i++) {
  sandbox.window.trip(1.3,false,i/30);
  const walking = at(now+16);
  assert(walking.walk > .5 && walking.run === 0 && walking.side > .8);
  feet.add(Math.round(walking.legs[0].foot[0]));
}
assert(feet.size > 6);
assert(run("follower.x===0 && follower.y===-20"));
sandbox.window.popupMode(false,true);
const docked = at(now+420);
assert.equal(docked.sit,1);
sandbox.window.motion(120,-12,1200,true);
sandbox.window.react(3,true,-120);
at(now+200);
assert(run("parked && !tumble && !dragging && !loading && gait===0"));
assert.equal(balls,0);
sandbox.window.popupMode(false,true,true);
for (let i=0; i<=30; i++) {
  sandbox.window.trip(-1.2,true,i/30);
  const running = at(now+16);
  if (i>5) assert(running.run > .85 && running.side < -.8);
}
assert.equal(balls,0);
const arrived = run("lastBody.slice()");
sandbox.window.popupMode(false,false);
at(now+16);
assert.equal(balls,1);
assert(run("lastBody").every((v,i)=>Math.abs(v-arrived[i])<.1), "visible jump at handoff");
balls=0;
sandbox.window.popupMode(true,false);
at(now+20);
assert.equal(balls,0);
sandbox.window.popupMode(false,false);
at(now+25);
assert.equal(balls,1);
assert(run("!parked && !popup && !needsPaint"));
sandbox.hotspot=originalHotspot;
console.log("Walk from the current pose, sit, input suppression, gallop and seamless ball handoff passed.");

// An occluded WebView may get no animation frames at all. Feed only the
// native clock and movement samples for these strides.
sandbox.window.popupMode(true);
for (const [dx, velocity] of [[4,80],[-40,800]]) {
  const poses = new Set();
  for (let i=0; i<36; i++) {
    now+=50;
    sandbox.window.motion(dx,0,velocity,false);
    sandbox.window.popupFrame();
    if(i<20) continue;
    const pose = run("skeleton(performance.now())");
    assert(pose.walk>.9 && pose.side*Math.sign(dx)>.95);
    assert(velocity<100 ? pose.run<.1 : pose.run>.9);
    poses.add(pose.legs.map(l=>l.foot.map(Math.round).join(",")).join(" "));
  }
  assert(poses.size>=6, "Windows panel cat stayed static");
}
sandbox.window.popupMode(false);
console.log("Windows panel walk and run advance without requestAnimationFrame.");

// Exercise the actual ninth configureCat argument sent by the Rust tracker.
function studio(options) {
  sandbox.window.configureCat(100,0xe87828,true,0x112233,2,0x887766,4,true,options);
}
studio({eye:0x00ff00,edge:0xf28c2e,mark:0x908015,width:13,ballSize:125,toySize:70});
assert(run("yellow==='#00ff00' && white==='#f28c2e' && marking==='#908015' && strokeWidth===1.3"));
assert(Math.abs(run("ballRadius()")-5.65*1.25)<.001);
studio({pointer:false,toy:false,effects:Array(17).fill(false)});
assert(run("ballRadius()>=2 && markerStyle().design===0"));
sandbox.window.react(1,true,-120);
sandbox.window.motion(23,8,800,true);
assert(run("!dragging && !tumble && !loading"));
at(now+25);
assert.equal(at(now+50000).sleep,0);
studio({sitTime:2,lieTime:6,sleepTime:15});
run("active=performance.now();wakeAt=shakeAt=swatAt=-Infinity");
assert.equal(at(now+2450).sit,1);
assert.equal(at(now+4200).lie,1);
assert.equal(at(now+9200).sleep,1);
sandbox.window.popupMode(false,true,true);
sandbox.window.trip(1.1,true,1,false);
for(let i=0;i<12;i++)at(now+17);
assert(run("tripMotion.running && !tripMotion.returning && follower.x===0 && follower.y===-20"));
sandbox.window.popupMode(false,true,true);
sandbox.window.trip(-1.1,false,1,true);
for(let i=0;i<12;i++)at(now+17);
assert(run("!tripMotion.running && tripMotion.returning && follower.x>18"));
sandbox.window.popupMode(false,false);
assert(run("follower.x>18"));
console.log("Studio colouring, marker, disabled reactions, custom idle times and reversed trip gaits passed.");

// A suspended or just-shown overlay must never claim a visible click marker.
const reports = [];
sandbox.window.__TAURI__.core.invoke = (cmd, data) => {
  if (cmd === "painted") reports.push(data.visible);
  return Promise.resolve();
};
at(now+17);
sandbox.window.suspendOverlay();
now+=3200;
run("requestDraw(); heartbeat()");
assert.equal(run("frame"),null);
assert.equal(reports.at(-1),false);
sandbox.window.popupMode(false);
assert(run("frame != null && needsPaint"));
at(now+17);
assert.equal(reports.at(-1),true);
sandbox.document.hidden=true;
run("heartbeat()");
assert.equal(reports.at(-1),false);
console.log("Suspend, resume and fresh marker confirmation passed.");
