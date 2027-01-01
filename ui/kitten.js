"use strict";

// A yaw of zero looks at the viewer. The spine, foot tracks and head have
// separate turning speeds, so a change of direction travels down the body.
let yaw = -1.1, aim = yaw, gaze = yaw, tailYaw = yaw, gait = 0;
let travelX = 0, travelY = 0;
const arc = (from, to) => Math.atan2(Math.sin(to - from), Math.cos(to - from));
const steer = (from, to, k) => from + arc(from, to) * k;
const response = (dt, rate) => 1 - Math.exp(-dt * rate);
const follower = { x: 24, y: -27 };
const walkLength = 26;
const floorScale = (side, depth) => Math.hypot(side, .42*depth);

let movedAt = -Infinity, deltaX = 0, deltaY = 0, pending = 0, trail = 0;
let pivot = 0, pivotLift = 0;

function aimAt(dx, dy, velocity, now) {
  if (!dx && !dy) return;
  if (now - movedAt > 155) travelX = travelY = speed = 0;
  movedAt = now;
  deltaX += dx / size;
  deltaY += dy / size;
  travelX += dx;
  travelY += dy;
  const distance = Math.hypot(travelX, travelY);
  if (distance >= 2.2) {
    const direction = Math.atan2(travelX, travelY);
    // Pivot on a reversal. Interpolating a half-turn makes the kitten
    // moonwalk for several frames and sweeps its tail through its head.
    if (Math.abs(arc(yaw, direction)) > 1.65) {
      aim = yaw = gaze = tailYaw = direction;
      pending = 0;
    } else {
      aim = steer(aim, direction, distance > 5 ? .85 : .62);
    }
    travelX = travelY = 0;
  }
  speed = mix(speed, velocity / size, .38);
}

function chaseOffset(direction) {
  const sx = Math.sin(direction), z = Math.cos(direction);
  const rear = ease((-z-.16)/.84);
  const offset=tuning.gap-40;
  return [-sx*(26+Math.max(-z,0)*14+offset*.78), -24-Math.max(0,z)*10+61*rear-z*offset*.55];
}

function follow(dt, now) {
  if (parked) {
    yaw = steer(yaw, aim, response(dt, 28));
    gaze = steer(gaze, aim, response(dt, 44));
    tailYaw = steer(tailYaw, yaw, response(dt, 13));
    if (tripMotion) {
      active = now;
      gait = mix(gait, 1, response(dt,36));
      speed = tripMotion.running ? 650 : 110;
      const pace = (tripMotion.returning?tuning.returnSpeed:tuning.awaySpeed)/100;
      step = (step+dt*tau*(tripMotion.running?4.1:3.2)*pace*rate())%tau;
    }
    return;
  }
  const idle = now - movedAt;
  const distance = Math.hypot(deltaX,deltaY);
  const resting = now - active > 600 && !loading && !dragging && !tumble;
  if (resting) {
    // Look towards the ball from the side we actually stopped on.
    const side = Math.abs(follower.x) < 3 ? facing : Math.sign(follower.x);
    aim = steer(aim, -side * .86, response(dt, 7));
  }
  const turnRate=2**((tuning.turning-70)/45);
  const settle=2**((58-tuning.smooth)/46);
  yaw = steer(yaw, aim, response(dt, 36*turnRate));
  gaze = steer(gaze, aim, response(dt, 53*turnRate));
  tailYaw = steer(tailYaw, yaw, response(dt, 13*turnRate));
  const sx = Math.sin(yaw), z = Math.cos(yaw);
  const [targetX,targetY] = chaseOffset(yaw);

  // The native window follows the pointer exactly. Spend only the distance
  // actually travelled changing sides, so the body never slides backwards
  // across the pointer when the mouse reverses.
  const oldX = follower.x, oldY = follower.y;
  const baseX = oldX + sx*trail, baseY = oldY + z*trail + pivotLift;
  const gap = Math.hypot(targetX-baseX,targetY-baseY);
  // A single fast sample can already have crossed the entire gap.
  const blend = resting ? response(dt, 10*settle) :
    Math.min(1, Math.max(response(dt,32*settle), distance*settle/48), distance / Math.max(.001,gap));
  const closing = Math.max(0, (targetX-baseX)*sx + (targetY-baseY)*z);
  trail = Math.min(7, trail + Math.max(0,distance-closing*blend)*.14) * Math.exp(-dt*17*settle);
  follower.x = mix(baseX,targetX,blend) - sx*trail;
  follower.y = mix(baseY,targetY,blend) - z*trail;
  const forward = Math.max(0,(deltaX+follower.x-oldX)*sx + (deltaY+follower.y-oldY-pivotLift)*z);
  deltaX = deltaY = 0;

  // In a slow switchback the ball can take several steps to pass the
  // cat. Plant the paws and watch it cross, turning through front view.
  pivot = ease((Math.abs(sx)-.76)/.22) * ease((follower.x*sx+24)/16);
  pivotLift = 9*pivot*ease((26-Math.abs(follower.x))/21);
  follower.y -= pivotLift;

  // Walk one cycle per 26 drawing units. The long axis of the floor
  // shortens in depth. At desktop sprint speeds cap cadence to keep each
  // paw swing readable, with at most one short input sample in reserve.
  if (idle > 130) speed = 0;
  const moving = idle < 75 && (forward > .02 || gait > 0);
  const pace = loading ? 1 : moving ? 1-.86*pivot : 0;
  gait = mix(gait, pace, response(dt, pace > gait ? 38 : 27));
  if (gait < .008) gait = 0;
  if (loading || tumble || idle > 75) pending = 0;
  else pending += forward / (walkLength * floorScale(sx,z));
  const cadence = mix(4.25,1/.44,ease((speed-130)/430));
  const advance = loading ? dt*2.65 : Math.min(pending,dt*cadence);
  pending = Math.max(0,Math.min(.1,pending-advance));
  const frequency=mix(tuning.pace,tuning.rushing,ease((speed-130)/430))/100;
  step = (step + advance*tau*frequency*rate()) % tau;
}

// Phase zero is touchdown. During stance the paw travels back at the
// ground speed. It then folds, swings ahead and opens before touching down.
function pawCycle(phase, run) {
  phase -= Math.floor(phase);
  const stance = mix(.56,.34,run);
  const reach = mix(walkLength*.56/2,10.5,run);
  if (phase < stance) return { stride: reach*(1-2*phase/stance), rise: 0 };
  const swing = (phase-stance)/(1-stance);
  const arcHeight = Math.sin(Math.PI*swing);
  return { stride: reach*(2*ease(swing)-1), rise: (4.7+run*1.8)*arcHeight*arcHeight };
}

function skeleton(now) {
  const idle = dragging ? Math.min(220,now-active) : Math.max(0, now-active);
  const t = now * rate() / 1000;
  const hold = (age,start,peak,release,end) =>
    ease((age-start)/(peak-start)) * (1-ease((age-release)/(end-release)));
  // A tiny nudge lets the full wake-up play. Continued travel shortens it
  // so the cat can follow immediately when the user is working.
  const wake = elapsed(now,wakeAt) + Math.max(0,wakeDistance-3)*90;
  const waking = wake < 2800;
  const stretch = !fx(3) ? 0 : Math.max(hold(wake,640,1190,1810,2430),
    loading || dragging || parked ? 0 : idle>=tuning.lieTime*1000 ? 0 : hold(idle-tuning.sitTime*1000,2400,3150,4250,5200));
  const shake = elapsed(now,shakeAt);
  const purr = hard ? 0 : hold(shake,120,490,1960,2600);
  const spin = hard ? ease(shake/830) : 0;
  const fall = hard ? hold(shake,810,1040,2000,2510) : 0;
  const turn = hard ? spin*2 : ease((shake-320)/1960);
  const chasing = loading ? elapsed(now,busyAt)%3200 : 0;
  const chase = loading ? 1-ease((chasing-1660)/300)+ease((chasing-2850)/350) : 0;
  const moving=fx(0)|| (fx(1)&&speed>130) ? gait:0;
  const walk = loading ? chase : Math.max(moving,purr*.54,Math.sin(spin*Math.PI))*(1-fall);
  const run = loading ? chase*.62 : fx(1) && !tuning.reduced ? ease((speed - 130) / 430) * walk : 0;
  const sit = loading ? 1-chase : Math.max((fx(2)?ease((idle-tuning.sitTime*1000)/365):0)*(1-stretch),1-ease((wake-390)/570),fall);
  const lie = loading ? 0 : Math.max((fx(4)?ease((idle-tuning.lieTime*1000)/550):0),1-ease((wake-90)/560),fall);
  const sleep = loading || !fx(5) ? 0 : ease((idle-tuning.sleepTime*1000)/500);
  const swipe = elapsed(now,swatAt)/(paws===3 ? 520 : 420);
  const windup = hold(swipe,0,.21,.245,.36);
  const swat = hold(swipe,.21,.34,.55,.92);
  const meow = hold(elapsed(now,meowAt),0,215,615,1100);
  const watch = Math.atan2(-follower.x,9);
  const twirl = tau * (turn + ease(chasing/1800)*2);
  const body = steer(yaw,watch,pivot) + twirl;
  const side = Math.sin(body), depth = Math.cos(body);
  const breath = Math.sin(t*tau/(sleep ? 3.6 : 4))*(sleep ? .87 : .56);
  const phase = step + (hard ? spin*3 : turn*4)*tau;
  const extension = Math.cos(phase+.46);
  const reach = run * Math.max(0,extension);
  const lift = Math.max(0, Math.cos(step+.63))*run*2.7;
  const bounce = tuning.reduced ? 0 : -Math.cos(2*phase-.32)*walk*(1-run);
  const bob = bounce*.58 + lift + breath*(1-walk*.75);
  // Project fore/aft, left/right and height onto a slightly elevated view.
  function project(long, lateral, height) {
    return [long*side + lateral*depth, 20 - height + long*depth*.42 - lateral*side*.28];
  }
  const chest = project(6+reach*2,0,mix(14+walk+bob+sit*2,8+breath,lie));
  const hips = project(-7-reach*3+sit*2-lie*4,0,mix(14+walk+lift+bounce*.46,9,sit));
  const head = project(10.2+reach*4-sit*4+lie*5,0,mix(26+walk+bob+sit*3-run*3,12+breath,lie));
  function bend(joint, forward, up) {
    joint[0] += side*forward;
    joint[1] += depth*forward*.42-up;
  }
  bend(hips,-stretch*2,stretch*4);
  bend(chest,stretch*2+swat*3-windup*3,-stretch*7-swat*4+windup*4+meow);
  bend(head,stretch+swat*2-windup*5-meow*2,-stretch*13-swat*6+windup*3+meow*3);
  bend(head,-fall*4,fall*2);
  const scale = floorScale(side,depth);
  const legs = [];
  for (const fore of [false,true]) {
    for (const sign of [-1,1]) {
      // Hind paws lead their diagonal partners slightly at a walk.
      // Close the gap within each pair for a bounding gallop.
      const offset = (fore ? 0 : mix(.57,.5,run)) + (sign < 0 ? mix(.5,.07,run) : 0);
      const cycle = pawCycle(phase/tau + offset,run);
      const stride = cycle.stride*walk*scale;
      const rise = cycle.rise*walk;
      let forward = fore ? 7 : mix(-7,-4,sit);
      forward = mix(forward,fore ? 14 : -7,lie);
      forward += fore ? 13*stretch : -2*stretch;
      const foot = project(forward,sign*4,3.45+rise+lie*.5);
      // On a diagonal, shorten the stride with perspective but keep
      // the contact path parallel to the actual screen displacement.
      foot[0] += stride*side;
      foot[1] += stride*depth;
      const root = fore ? chest : hips;
      const mid = pt(root,foot,.55);
      mid[0] += side * (fore ? -1 : 1) * (.82+rise*.43);
      const selected = fore && (paws & (sign < 0 ? 1 : 2));
      if (selected && windup) {
        foot.splice(0,2,...pt(foot,project(9,sign*4,19),windup));
        mid.splice(0,2,...pt(root,foot,.48));
        mid[1]+=windup*3;
      }
      if (fall) {
        foot.splice(0,2,...pt(foot,project(fore ? 12 : -8,sign*5,sign>0 ? 19 : 9),fall));
        mid.splice(0,2,...pt(root,foot,.55));
      }
      const striking = selected ? swat : 0;
      if (striking) {
        const target = [-follower.x + sign*3*depth, -follower.y + sign*2*side];
        const d = Math.hypot(target[0]-root[0], target[1]-root[1]);
        const end = pt(root,target,Math.min(1,24/Math.max(1,d)));
        foot[0] = mix(foot[0],end[0],striking);
        foot[1] = mix(foot[1],end[1],striking) - Math.sin(striking*Math.PI)*7;
        mid.splice(0,2,...pt(root,foot,.53));
      }
      legs.push({fore, sign, root, mid, foot, rise, striking, depth: (fore ? 6 : -6)*depth-sign*4*side});
    }
  }
  legs.sort((a,b)=>a.depth-b.depth);
  const wind = Math.sin(t*2.8 + walk*Math.sin(step)*.65);
  const tailAngle = steer(tailYaw,watch,pivot)+twirl-chase*.72-purr*.36;
  const tailSide = Math.sin(tailAngle);
  const tailDepth = Math.cos(tailAngle);
  const stream = run*(.64+.36*extension);
  const tail = [hips,
    [hips[0]-tailSide*9, hips[1]-3-tailDepth*5],
    [hips[0]-tailSide*(14+stream*6)+wind*3, hips[1]-18+stream*12-tailDepth*6],
    [hips[0]-tailSide*(10+stream*16)+wind*5 + depth*3, hips[1]-24+stream*20-tailDepth*5]];
  const rest = [hips,project(-16,0,2.5),project(-21,-side*5,1),project(-25+wind*2,-side*8,3+wind*1.5)];
  for (let i=1;i<4;i++) tail[i]=pt(tail[i],rest[i],sit);
  tail[3][0]+=side*stretch*6;
  tail[3][1]+=Math.sin(t*4)*stretch*2;
  const blink = Math.max(0,1-Math.abs((now%3740)-3450)/92);
  return {chest,hips,head,side,depth,legs,tail,lift,fall,swat,sleep,sit,lie,idle,walk,run,
    stretch,waking,windup,purr,meow,chase,
    view: steer(gaze,watch,pivot)+twirl+chase*.62,
    nod: side*(run*.09+lie*.18+swat*.18+stretch*.26-meow*.48+fall*.53) + Math.sin(step)*walk*.038,
    closed: Math.max(blink,sleep,lie*.32,stretch,purr,fall,1-ease(wake/390))};
}

// Tapered tabby markings are defined in each bone's local coordinates.
function stripe(x,y,width,length,lean) {
  ctx.beginPath();
  ctx.moveTo(x-width,y);
  ctx.quadraticCurveTo(x-width*.9,y+length*.65,x+lean,y+length);
  ctx.quadraticCurveTo(x+width,y+length*.64,x+width,y);
  ctx.fillStyle=marking;
  ctx.fill();
}

function drawFlank(hips,chest) {
  const dx=chest[0]-hips[0], dy=chest[1]-hips[1];
  const length=Math.hypot(dx,dy);
  ctx.save();
  ctx.translate(...hips);
  ctx.rotate(Math.atan2(dy,dx));
  if (dx<0) ctx.scale(1,-1);
  for (const [along,drop] of [[.09,8],[.41,10],[.73,6.5]]) {
    stripe(along*length,-7.4,Math.min(1.24,length*.105),drop,-.8);
  }
  ctx.restore();
}

// Taper the tail along its cubic centreline, retaining a rounded tip.
function drawTail(tail, edge, color) {
  let prev = tail[0];
  for (let i=1;i<=12;i++) {
    const t=i/12;
    const a=pt(tail[0],tail[1],t), b=pt(tail[1],tail[2],t), c=pt(tail[2],tail[3],t);
    const end=pt(pt(a,b,t),pt(b,c,t),t);
    const band = stripes && !edge && i>3 && i%3===1;
    line([prev,end], 5.2-3.45*t+edge, band ? marking : color);
    prev=end;
  }
}

// The ears overlap in profile. The eyes travel around the head and are
// occluded independently as the cat turns away.
function drawHead(p, edge, color) {
  const side = Math.sin(p.view), depth = Math.cos(p.view);
  const span = 1.1 + 5.8*Math.abs(depth);
  const dip = mix(-17,-10.2,ease(Math.abs(depth)/.65));
  const h = 9.6 + .6*Math.abs(depth);
  ctx.save();
  ctx.translate(...p.head);
  ctx.rotate(p.nod);
  if (p.faceScale) ctx.scale(p.faceScale,p.faceScale);
  ctx.beginPath();
  ctx.moveTo(-h,-1);
  ctx.bezierCurveTo(-h,-6,-span-2.4,-13,-span-.7,-16.6);
  ctx.quadraticCurveTo(-span,-18,-span+1.1,-16.8);
  ctx.lineTo(-span*.27,dip);
  ctx.quadraticCurveTo(0,dip+.65,span*.27,dip);
  ctx.lineTo(span-1.1,-16.8);
  ctx.quadraticCurveTo(span,-18,span+.7,-16.6);
  ctx.bezierCurveTo(span+2.4,-13,h,-6,h,-1);
  ctx.bezierCurveTo(h+1,11,-h-1,11,-h,-1);
  ctx.fillStyle=color;
  ctx.fill();
  if (edge) {
    ctx.lineWidth=edge;
    ctx.strokeStyle=color;
    ctx.stroke();
  } else {
    if (stripes) {
      ctx.save();
      ctx.clip();
      const centre=side*4.2;
      for (const d of [-1,0,1]) stripe(centre+d*3.7,-11,1.14,d ? 6.4 : 8,-d*1.2);
      if (Math.abs(side)>.48) {
        for (const y of [0,3]) stripe(-side*7,y,1.3,1.9,side*4.2);
      }
      ctx.restore();
    }
    if (p.curl>.3) {
      ctx.lineWidth=1.3;
      ctx.strokeStyle="#ffffff58";
      ctx.stroke();
    }
    if (depth>-.28) {
      ctx.beginPath();
      ctx.arc(0,-1,9,.68,2.46);
      ctx.strokeStyle="#ffffff25";
      ctx.lineWidth=.55;
      ctx.stroke();
    }
    for (const sign of [-1,1]) {
      const a=p.view+sign*.5;
      const visible = Math.cos(a);
      if (visible <= .04) continue;
      const x=Math.sin(a)*8.6, y=1.2 + sign*side*.4;
      const width=2.55*Math.min(1,visible*1.32);
      if (p.closed>.85) {
        line([[x-width,y],[x-width*.45,y+1.5],[x+width*.45,y+1.5],[x+width,y]],1.1,yellow);
      } else {
        const r=2.95*(1-p.closed);
        oval(x,y,width,r,yellow);
        oval(x+side*.16,y+.08,width*.61,r*.67,"#121116");
      }
    }
    if (depth>-.25 && p.meow>.05) oval(side*6,5,1.5,2*p.meow,"#ff9590");
  }
  ctx.restore();
}

function drawKitten(p) {
  for (const edge of outline ? [strokeWidth,0] : [0]) {
    const color=edge ? white : ink;
    drawTail(p.tail,edge,color);
    for (const leg of p.legs) {
      line([leg.root,leg.mid,leg.foot],6.9+edge,color);
      if (stripes && !edge && leg.fore) {
        const [x,y]=pt(leg.mid,leg.foot,.44);
        ctx.save();
        ctx.translate(x,y);
        ctx.rotate(Math.atan2(leg.foot[1]-leg.mid[1],leg.foot[0]-leg.mid[0]));
        line([[0,-2.65],[.5,0],[0,2.65]],1.25,marking);
        ctx.restore();
      }
      if (!leg.fore) oval(...leg.root,7.6+edge/2,8+edge/2,color);
    }
    line([p.hips,p.chest],15.4+edge,color);
    line([p.chest,p.head],13.5+edge,color);
    if (stripes && !edge) drawFlank(p.hips,p.chest);
    drawHead(p,edge,color);
  }
  if (p.depth < -.32) {
    ctx.save();
    ctx.globalAlpha = ease((-p.depth-.32)/.52);
    drawTail(p.tail,.95,"#ffffff40");
    drawTail(p.tail,0,ink);
    ctx.restore();
  }
  for (const leg of p.legs) {
    if (leg.striking>.15) {
      if (outline) oval(...leg.foot,3.5+strokeWidth/2,3.5+strokeWidth/2,white);
      oval(...leg.foot,3.65,3.65,ink);
      oval(...leg.foot,1.8,1.6,"#ffa8a2");
    }
  }
}

function groundShadow(width, height, alpha) {
  ctx.save();
  ctx.translate(2,20);
  ctx.scale(width,height);
  for (let i=6; i>0; i--) oval(0,0,.5+i/10,.2+i/7,"rgba(24,17,30,"+alpha/6+")");
  ctx.restore();
}
