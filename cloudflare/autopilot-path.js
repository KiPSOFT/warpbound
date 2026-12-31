// A server-owned, visual + authoritative flight track. This leaves route
// authorization, billing, and docking in the Worker.
const add = (a,b) => a.map((x,i)=>x+b[i]);
const sub = (a,b) => a.map((x,i)=>x-b[i]);
const scale = (a,k) => a.map(x=>x*k);
const dot = (a,b) => a.reduce((s,x,i)=>s+x*b[i],0);
const len = a => Math.hypot(...a);
const distance = (a,b) => len(sub(a,b));
const norm = a => scale(a,1/Math.max(len(a),1e-6));
const cross = (a,b) => [a[1]*b[2]-a[2]*b[1],a[2]*b[0]-a[0]*b[2],a[0]*b[1]-a[1]*b[0]];
const clamp = (x,a,b) => Math.max(a,Math.min(b,x));

function clearance(a,b,sphere) {
  const d = sub(b,a);
  const t = clamp(dot(sub(sphere.pos,a),d)/Math.max(dot(d,d),1e-6),0,1);
  return distance(add(a,scale(d,t)),sphere.pos);
}

function solidBodies(bodies,start,end) {
  return bodies.filter(b=>b.kind === "body" && !b.lane_id && !b.id?.endsWith("_kemeri")
      && Array.isArray(b.pos) && b.pos.length===3 && b.pos.every(Number.isFinite)
      && Number.isFinite(b.radius) && b.radius>0)
    .map(b=>({ pos:b.pos, radius:b.radius + 40,
      clear: Math.max(b.radius + 40,Math.min(b.radius + 520,distance(start,b.pos)-5,distance(end,b.pos)-5)) }));
}

export function navigablePath(start,end,bodies) {
  const solids = solidBodies(bodies,start,end);
  if (solids.some(s=>distance(start,s.pos)<s.radius-40 || distance(end,s.pos)<s.radius-40)) return null;
  const d = norm(sub(end,start));
  const axis = Math.abs(d[1])<0.8 ? [0,1,0] : [1,0,0];
  const right = norm(cross(d,axis));
  const up = norm(cross(right,d));
  const points = [start,end];
  for (const s of solids) {
    if (clearance(start,end,s) >= s.clear*2) continue;
    for (const axial of [-1,0,1]) {
      for(let k=0;k<8;k++) {
        const a = k*Math.PI/4;
        const side = add(scale(right,Math.cos(a)),scale(up,Math.sin(a)));
        points.push(add(s.pos,scale(add(side,scale(d,axial)),s.clear*1.27)));
      }
    }
  }
  const valid = (a,b) => solids.every(s => {
    // A near-surface start may leave radially; it may not enter the body.
    const limit = Math.min(s.clear,distance(a,s.pos),distance(b,s.pos));
    return limit >= s.radius-40 && clearance(a,b,s) >= limit - 0.001;
  });
  if (valid(start,end)) return [start,end];
  const distances = points.map((_,i)=> i===0 ? 0 : Infinity);
  const previous = points.map(()=>-1);
  const seen = new Set();
  while (!seen.has(1)) {
    let current = -1;
    for(let i=0;i<points.length;i++) {
      if(!seen.has(i) && Number.isFinite(distances[i]) &&
        (current<0 || distances[i] < distances[current])) current=i;
    }
    if(current<0) return null;
    seen.add(current);
    for(let i=1;i<points.length;i++) {
      if(seen.has(i)) continue;
      const next = distances[current]+distance(points[current],points[i]);
      if(next >= distances[i] || !valid(points[current],points[i])) continue;
      distances[i]=next;
      previous[i]=current;
    }
  }
  const route=[];
  for(let i=1;i>=0;i=previous[i]) route.unshift(points[i]);
  return route;
}

export const lengthOfPath = points => points.slice(1).reduce((s,p,i)=>s+distance(p,points[i]),0);

function samplePath(points, progress) {
  const last = points.at(-1);
  let left = progress * lengthOfPath(points);
  for(let i=1;i<points.length;i++) {
    const segment = sub(points[i],points[i-1]);
    const length = len(segment);
    if(length > 1e-6 && left <= length) return add(points[i-1],scale(segment,left/length));
    left -= length;
  }
  return last;
}

// Keep in sync with Station::docking_port (authored meshes face -Z).
export function dockingPort(st) {
  const dims = {hub:[-.57,.49,.30],trade_hub:[-.57,.49,.30],research:[-.54,.39,.27],
    outpost:[-.91818,.35107,.24305],mining:[-.50,.40,.28],mining_post:[-.50,.40,.28],
    refinery:[-.72,.41,.29],shipyard:[-.77,.36,.25]};
  const [front,width,height] = st.under_construction ? [-.91,1.84,.84] : (dims[st.kind] || dims.outpost);
  const mouth = st.under_construction ? -45 : -92.5;
  const radius = st.radius || 220, exterior = 1.18*radius;
  const scale = exterior / (st.under_construction ? 65 : Math.max(38/width,28/height));
  const origin = sub(st.pos,[0,st.under_construction ? .1*exterior : 0,mouth*scale-front*exterior]);
  return {origin, scale, mouth, approach:[origin[0],origin[1],st.pos[2]-radius*1.38-180],
    berth:add(origin,[0,-scale,20*scale])};
}

export function flightTrack({from,start,destination,sameSystem,bodies,speed,warpSeconds,station,now}) {
  const port = station && typeof station === "object" ? dockingPort(station) : null;
  let goal = port ? port.approach : destination;
  if(port && sameSystem) {
    const front=port.origin[2]+port.mouth*port.scale;
    if(Math.hypot(start[0]-port.origin[0],start[1]-port.origin[1])<=75 && start[2]<front-20) {
      goal=[port.origin[0],port.origin[1],clamp(start[2],port.approach[2],front-80)];
    }
  }
  // Never take the shortcut through the outer station hull when arriving from
  // the side/back. The only permitted penetration is the final entrance lane.
  const obstacles = port ? [...bodies,{id:"docking_hull",kind:"body",pos:station.pos,
    radius:(station.radius || 220)*1.18}] : bodies;
  let points;
  if(sameSystem) {
    points = navigablePath(start,goal,obstacles);
  } else {
    const offsets = [[0,45,-1850],[0,45,1850],[1850,45,0],[-1850,45,0],[0,1850,0]];
    for(const offset of offsets) {
      points = navigablePath(add(goal,offset),goal,obstacles);
      if(points) break;
    }
  }
  if(!points) return null;
  const cruise = Math.max(1,Math.ceil(lengthOfPath(points)/Math.max(95,speed)));
  let dockSeconds = 0;
  if (port) {
    const finalPath = navigablePath(goal,port.berth,bodies);
    if (!finalPath || finalPath.length!==2) return null;
    dockSeconds = Math.max(4, Math.ceil(distance(goal,port.berth)/130));
    points.push(port.berth);
  }
  const duration = port ? cruise+dockSeconds : Math.max(2,Math.ceil(lengthOfPath(points)/Math.max(95,speed)+(station?1.3:0)));
  return {
    id:crypto.randomUUID(), source_system_id:from, start_pos:start,
    start_unix:now, approach_unix:now+(sameSystem?0:warpSeconds),
    arrive_unix:now+(sameSystem?0:warpSeconds)+duration, points,
    station:Boolean(station), warp:!sameSystem, dock_seconds:dockSeconds,
  };
}

export function sampleFlight(track, now) {
  const approach = now>=track.approach_unix;
  if (!approach) {
    const stage = now < track.start_unix + 2 ? "warp_charging" : "warp_transit";
    return { pos:track.start_pos, stage };
  }
  const duration = track.arrive_unix-track.approach_unix;
  const elapsed = clamp(now-track.approach_unix,0,duration);
  const dockSeconds = track.dock_seconds || 0;
  const dockStart = duration-dockSeconds;
  const entering = dockSeconds>0 && elapsed>=dockStart;
  const pos = entering
    ? (elapsed>=duration ? track.points.at(-1) : add(track.points.at(-2),scale(sub(track.points.at(-1),track.points.at(-2)),
        1-Math.pow(1-clamp((elapsed-dockStart)/dockSeconds,0,1),1.6))))
    : samplePath(dockSeconds>0 ? track.points.slice(0,-1) : track.points,
        elapsed / Math.max(.001,dockStart));
  return { pos, stage:track.warp && elapsed<1.1 ? "warp_arrival" :
      track.station && (entering || (!dockSeconds && duration-elapsed<1.3)) ? "docking" : "cruising" };
}

export function flightWire(ap, now) {
  const track=ap?.track;
  if(!track) return null;
  const t=now-track.approach_unix;
  return {
    id:track.id, elapsed:t, duration:track.arrive_unix-track.approach_unix,
    points:t>=0 ? track.points : [], station:track.station, warp:track.warp, dock_seconds:track.dock_seconds || 0,
  };
}
