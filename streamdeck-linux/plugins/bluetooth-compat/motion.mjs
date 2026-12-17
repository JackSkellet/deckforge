// Bounded status motion. Times follow the original plugin; artwork is independent.
export function statusLevel(action, lit, now, enabled = true) {
  const target = lit ? 1 : 0;
  const transition = action.transition;
  let current = action.lit ? 1 : 0;
  if (transition) {
    const progress = Math.max(0, Math.min(1, (now-transition.at)/transition.duration));
    current = transition.from+(transition.to-transition.from)*(1-(1-progress)**3);
  }
  if (!enabled) {
    delete action.transition;delete action.lit;return target;
  }
  if (action.lit !== undefined && action.lit !== lit && ['device','radio'].includes(action.kind)) {
    action.transition={from:current,to:target,at:now,duration:action.kind==='radio'?360:lit?405:315};
  }
  action.lit=lit;
  if (action.kind==='device' && action.busy) {
    const phase=(Math.max(0,now-action.busySince)/55)%24/12;
    return 1-Math.abs(phase-1);
  }
  if (!action.transition) return target;
  const progress=Math.max(0,Math.min(1,(now-action.transition.at)/action.transition.duration));
  const value=action.transition.from+(action.transition.to-action.transition.from)*(1-(1-progress)**3);
  if(progress===1)delete action.transition;
  return value;
}
export function blend(from,to,amount) {
  return '#'+[1,3,5].map(i=>Math.round(parseInt(from.slice(i,i+2),16)*(1-amount)+parseInt(to.slice(i,i+2),16)*amount).toString(16).padStart(2,'0')).join('');
}
