// Plugin-owned metadata only. Never submit a prompt or reopen a session here.
const UUID=/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;
const HEX=/^[a-f0-9]{64}$/;
export function releaseManualWriter(state,owner){
 if(state.manualWriter!==owner)return;
 state.manualWriter=null;state.manualSubmitting=false;
}
export async function expireManualWriter($,state){
 const owner=state.manualWriter;if(!owner){
  // A refused command is terminal in its receipt, not a permanently sick receiver.
  // Native decisions and uncertain submissions keep their separate fences.
  if(!state.manualSubmitting&&['AGBRIO_COMMAND_TARGET_INVALID','AGBRIO_COMMAND_WRITER_BUSY'].includes(state.manualError))state.manualError=null;
  return;
 }
 const at=await $.clock.now();if(state.manualWriter!==owner||at<owner.deadline)return;
 owner.expired=true;releaseManualWriter(state,owner);
 if(!owner.nativeSubmitted)state.manualError='AGBRIO_COMMAND_SUBMIT_TIMEOUT';
}
export async function reportManualHealth($,state){
 if(!state.identity||state.stopped||state.manualHealthInFlight)return;
 const code=state.manualError??null,busy=!!state.manualWriter,ack=(state.manualCompacted??[]).slice(0,16);
 const signature=JSON.stringify([code,busy,ack]);
 if(state.manualHealthReported===signature)return;
 state.manualHealthInFlight=true;try{const response=await $.http.fetch(`${state.origin}/v1/claude-code/manual-status`,{method:'POST',headers:{'content-type':'application/json',authorization:`Bearer ${state.token}`},body:JSON.stringify({sessionId:state.identity.sessionId,instanceId:state.instanceId,cwd:state.identity.cwd,manualError:code,writerBusy:busy,compacted:ack})});
 if(!response.ok)throw Error('AGBRIO_MANUAL_STATUS_UNCONFIRMED');
 state.manualHealthReported=signature;state.manualCompacted=(state.manualCompacted??[]).filter(v=>!ack.some(done=>done.requestId===v.requestId&&done.textSha256===v.textSha256));}finally{state.manualHealthInFlight=false;}
}
export function retiredKey(id){return `agbrio-manual-retired-v2:${id}`;}
async function digest(text){return Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256',new TextEncoder().encode(text)))).map(v=>v.toString(16).padStart(2,'0')).join('');}
function queuedAck(state,c){const list=state.manualCompacted??=[];if(!list.some(v=>v.requestId===c.requestId))list.push({requestId:c.requestId,textSha256:c.textSha256});}
export async function compactManualMarkers($,state,candidates){
 if(!Array.isArray(candidates)||state.manualCompacting)return;
 state.manualCompacting=true;
 try{const at=await $.clock.now();for(const c of candidates.slice(0,16)){
  if(!UUID.test(c.requestId??'')||!HEX.test(c.textSha256??'')||!UUID.test(c.messageId??'')||!Number.isSafeInteger(c.confirmedAt)||c.confirmedAt>at-7*86400000)continue;
  const key=`agbrio-manual-v1:${c.requestId}`,old=await $.store.get(key);
  if(!old){const bucket=await $.store.get(retiredKey(c.requestId));if(bucket?.m===c.messageId)queuedAck(state,c);continue;}
  const r=old.receipt;if(r?.status!=='SENT'||r.sessionId!==c.sessionId||r.cwd!==c.cwd||r.messageId!==c.messageId||r.textSha256!==c.textSha256)continue;
  const fp=JSON.stringify([r.sessionId,r.cwd,r.textSha256]);
  const bucket={f:await digest(fp),m:r.messageId};
  // Durable dedupe tombstone MUST precede removal; interrupted compaction is safe.
  await $.store.set(retiredKey(c.requestId),bucket);
  await $.store.delete(key);
  queuedAck(state,c);
 }}finally{state.manualCompacting=false;}
}
