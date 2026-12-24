import {releaseManualWriter,expireManualWriter,reportManualHealth,retiredKey,compactManualMarkers} from './manual-lifecycle.mjs';
import {unwrapPluginPrompt} from './prompt-frame.mjs';
import {publishQuota,registerQuota} from './quota.mjs';
import {registerOwnerRequests,flushOwnerReceipts,releaseOwnerRequests} from './owner-requests.mjs';
import {registerCodexWait,initCodexWait,tickCodexWaits,appendCodexWait} from './codex-wait.mjs';
import {tickResourceNotice,appendResourceNotice,registerResourceExpiry} from './resource-notice.mjs';
import {tickTaskNotices,appendTaskNotice,prepareInlineTaskNotices,finishInlineTaskNotices,resumeDeferredTaskNotices} from './codex-notices.mjs';
// Official Claude Code Mods API. This module imports no Node/process/model APIs.
// It is NOT installed or enabled by building Starling.
const nativeId = value => typeof value === 'string' && /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/.test(value);
export function hostOrigin(value) {
  const u = new URL(value);
  if (u.protocol !== 'http:' || !['127.0.0.1', '[::1]'].includes(u.hostname) || !u.port || u.username || u.password || u.pathname !== '/' || u.search || u.hash) throw new Error('AGBRIO_LOCAL_HOST_REQUIRED');
  return u.origin;
}
function diagnostic(state) {
  return JSON.stringify({pluginVersion:'0.2.0',mode:'OWNER_MANUAL_INPUT',phase:state.phase,error:state.error,manualError:state.manualError??null,httpStatus:state.httpStatus,identityReady:!!state.identity,pendingEvents:state.pending.length,droppedEvents:state.droppedEvents??0,deliveredEvents:state.delivered,writesEnabled:false,manualInputProtocol:1,codexWaitProtocol:state.codexWaitReady?1:null,resourceNoticeProtocol:2,taskNoticeProtocol:3,inlineNoticeSupported:state.taskInlineSupported??false,taskNoticeDelivery:state.taskNoticeDelivery??null,taskNoticeSubmitError:state.taskNoticeSubmitError??null,taskNoticeAckError:state.taskNoticeAckError??null,taskSubscriptions:state.taskSubscriptions?.length??0,taskNoticeError:state.taskNoticeError??null,taskNoticeHttpStatus:state.taskNoticeHttpStatus??null});
}
function errorCode(state, error) {
  const message=typeof error?.message==='string' ? error.message : '';
  return /^AGBRIO_[A-Z0-9_]+$/.test(message) ? message : `AGBRIO_${state.phase}_FAILED`;
}
function noteError(state, error) {
  state.error=errorCode(state, error);
}
async function report($, state) {
  const key=`${state.phase}:${state.error}:${state.httpStatus}`;
  if(state.reported===key)return;
  state.reported=key;
  // Only allowlisted stage/code/counters. Never exception text, URL, ID or secret.
  try {await $.ui.log(`Starling connection: ${diagnostic(state)}`);} catch {}
}
async function flush($, state) {
  while (state.pending.length) {
    state.phase='HTTP';
    state.httpStatus=null;
    let response;
    try { response = await $.http.fetch(`${state.origin}/v1/claude-code/events`, {method: 'POST', headers: {'content-type': 'application/json', authorization: `Bearer ${state.token}`, 'x-agbrio-control-version':'1','x-agbrio-plugin-version':'0.2.0'}, body: JSON.stringify(state.pending[0])}); } catch {throw new Error('AGBRIO_HTTP_UNAVAILABLE');}
    if(!response||typeof response!=='object'||typeof response.ok!=='boolean')throw new Error('AGBRIO_HTTP_RESPONSE_INVALID');
    state.httpStatus=Number.isInteger(response.status) ? response.status : null;
    if (!response.ok) throw new Error('AGBRIO_ADAPTER_DELIVERY_UNCONFIRMED');
    let envelope;try{envelope=JSON.parse(response.text||'{}');}catch{throw new Error('AGBRIO_COMMAND_RESPONSE_INVALID');}
    const event=state.pending.shift();
    // Host acknowledges permanent rejections so a bad event cannot wedge FIFO.
    // Only a missing registration permits a new metadata-only start.
    if(envelope.accepted===false){
      const missing=envelope.rejected==='CLAUDE_SESSION_NOT_REGISTERED';
      if(missing&&event.kind==='HEARTBEAT')state.registrationMissing=true;
      state.phase='REJECTED';
      state.error=missing?'AGBRIO_SESSION_NOT_REGISTERED':'AGBRIO_EVENT_REJECTED';
      await report($,state);
      continue;
    }
    if(event.kind==='HEARTBEAT'){state.registrationMissing=false;state.registrationAttempts=0;}
    const recovered=state.error!==null;state.delivered++;state.phase='CONNECTED';state.error=null;if(recovered){state.reported=null;await report($,state);}
    // Native prompt submission may wait for an entire turn. It must not hold
    // observation/liveness delivery behind that wait. The durable Host offer
    // and manualActive/receipt journal still fence every physical submission.
    if(envelope.manualRetention)void compactManualMarkers($,state,envelope.manualRetention).then(()=>reportManualHealth($,state)).catch(()=>{state.manualCleanupError='AGBRIO_MANUAL_RETENTION_UNCONFIRMED';});
    if(envelope.command)void acceptManual($,state,envelope.command).catch(error=>{state.manualError=errorCode(state,error);void reportManualHealth($,state).catch(()=>{});});
  }
}
/** A desktop "spare" session starts in a temporary folder and later moves into
 * its real project; follow the session's current folder. */
export async function refreshCwd($, state) {
  // Only a spare session moves into its project. A normal session keeps its root even
  // when its working directory changes during a turn (for example into a subfolder).
  if (!state.identity || !/[\\/]\.claude[\\/]spares[\\/]spare-/i.test(state.identity.cwd)) return;
  try { const cwd = await $.session.cwd(); if (typeof cwd === 'string' && cwd && cwd !== state.identity.cwd) state.identity = {...state.identity, cwd}; } catch {}
}
export function emit($, state, kind, extra = {}) {
  if (!state.identity || state.stopped) return Promise.resolve();
  // While Starling is unreachable, at most one heartbeat waits: a liveness signal
  // must never fill the queue and switch this session's connection off.
  if (kind === 'HEARTBEAT' && state.pending.some(item => item.kind === 'HEARTBEAT')) { state.queue = state.queue.catch(() => {}).then(() => flush($, state)); return state.queue; }
  if(kind==='HEARTBEAT'&&state.registrationMissing&&(state.registrationAttempts??0)<2){
    state.registrationMissing=false;
    state.registrationAttempts=(state.registrationAttempts??0)+1;
    void emit($,state,'SESSION_START',{turnId:null}).catch(()=>{}); // flush stays serialized
  }
  const event = {...state.identity, eventId: crypto.randomUUID(), instanceId: state.instanceId, sequence: ++state.sequence, kind, turnId: state.turnId, text: null, completedAt: null, ...extra};
  const content = state.pending.filter(item => item.kind !== 'HEARTBEAT');
  if (content.length >= 64 || content.reduce((bytes,item)=>bytes+new TextEncoder().encode(JSON.stringify(item)).length,0)+new TextEncoder().encode(JSON.stringify(event)).length>4_000_000) {
    // Keep all already-admitted event identities. Backpressure is not session
    // shutdown: drain/retry remains live and native transcript reads own history.
    state.droppedEvents=(state.droppedEvents??0)+1;
    state.error='AGBRIO_ADAPTER_QUEUE_FULL';
    state.queue=state.queue.catch(()=>{}).then(()=>flush($,state));
    void state.queue.catch(async error=>{noteError(state,error);await report($,state);});
    void report($,state);
    return Promise.reject(new Error('AGBRIO_ADAPTER_QUEUE_FULL'));
  }
  state.pending.push(event);
  state.queue = state.queue.catch(() => {}).then(() => flush($, state));
  return state.queue;
}
// The Claude module loader statically checks every helper receiving the SDK.
async function ensureStatus($,state){
  if(state.statusReady)return;
  try{
    await $.command.register({name:'starling-status',description:'Read local Starling observation connection state; no model calls',immediate:true});
    state.statusReady=true;
  }catch{/* A later main-session callback can retry. */}
}
async function configurationDiagnostic($,state){
  await ensureStatus($,state);
  await report($,state);
}
// Reload can attach in the middle of a session. Only native main-session
// callbacks can re-open it. Timers never restart a stopped publisher.
function ensureTimers($,state){
  // Each timer belongs to this plugin instance. A partial setup failure must
  // leave the other timer running and retry only the missing one next turn.
  if(!state.noticeTimer)try{
    $.clock.every(1_000,async()=>{
      if(state.stopped)return;
      try{await tickTaskNotices($,state);}
      catch(error){state.taskNoticeError=error?.message??'AGBRIO_NOTICE_SOURCE_UNAVAILABLE';state.taskNoticeHttpStatus=error?.httpStatus??null;}
    });
    state.noticeTimer=true;
  }catch{state.error='AGBRIO_NOTICE_TIMER_FAILED';void report($,state);}
  if(!state.heartbeatTimer)try{
    $.clock.every(5_000,async()=>{
      if(state.stopped)return;
      try{await refreshCwd($,state);}catch{}
      try{await flushOwnerReceipts($,state);}catch{/* owner receipt retries independently */}
      try{await expireManualWriter($,state);await flushReceipt($,state);}catch(error){state.manualError=errorCode(state,error);}
      try{await reportManualHealth($,state);}catch{/* Health retries; no prompt replay. */}
      try{await emit($,state,'HEARTBEAT');}catch(error){noteError(state,error);await report($,state);}
      try{await tickCodexWaits($,state);}catch{/* wait failure cannot disable observation or a manual receipt */}
      try{await tickResourceNotice($,state);}catch{/* optional metadata */}
      try{await publishQuota($,state);}catch{/* optional metadata */}
    });
    state.heartbeatTimer=true;
  }catch{state.error='AGBRIO_HEARTBEAT_TIMER_FAILED';void report($,state);}
}
function ensurePublisher($,state) {
  if(state.phase==='CONFIGURATION')return configurationDiagnostic($,state).then(()=>false);
  if(state.starting)return state.starting;
  if(state.identity&&!state.stopped){ensureTimers($,state);return Promise.resolve(true);}
  const generation=state.epoch;
  state.starting=(async()=>{
    try {
      await ensureStatus($,state);
      state.phase='SESSION_ID';const sessionId=await $.session.id();
      state.phase='CWD';const cwd=await $.session.cwd();
      state.phase='VERSION';const {version}=await $.session.version();
      if(!nativeId(sessionId)||!cwd||typeof cwd!=='string'||!/^\d+\.\d+\.\d+$/.test(version))throw new Error('AGBRIO_NATIVE_IDENTITY_UNAVAILABLE');
      if(state.identity&&sessionId!==state.identity.sessionId)throw new Error('AGBRIO_NATIVE_SESSION_CHANGED');
      if(!state.identity){
          await initCodexWait($,state);
      }
      if(state.epoch!==generation)return false;
      state.identity??={sessionId,cwd,version};
      state.stopped=false;state.turnId=null;state.registrationMissing=false;
      void emit($,state,'SESSION_START').then(async()=>{try{await publishQuota($,state);}catch{}}).catch(async error=>{noteError(state,error);await report($,state);});
      ensureTimers($,state);
      return true;
    } catch(error){noteError(state,error);void report($,state);return false;}
  })().finally(()=>{state.starting=null;});
  return state.starting;
}
export async function finishNativeDecision($,state,e){
  if(!e.agent_id&&!e.agentId&&state.nativeDecisionTools.delete(e.tool_use_id)&&!state.nativeDecisionTools.size&&!state.stopped){
    if(state.manualError==='AGBRIO_COMMAND_NATIVE_DECISION_PENDING'){state.manualError=null;void reportManualHealth($,state).catch(()=>{});}
    if(state.resourceBusy)void emit($,state,'RUNNING').catch(()=>{});
  }
}
export function register(on, options) {
  const state = {identity:null,epoch:0,sequence:0,turnId:null,stopped:false,queue:Promise.resolve(),pending:[],phase:'CONFIGURATION',error:null,httpStatus:null,delivered:0,reported:null};
  on('command.run', {command:'starling-status'}, async () => ({text:diagnostic(state)}));
  try{state.origin=hostOrigin(options?.hostUrl);}catch{state.error='AGBRIO_LOCAL_HOST_REQUIRED';}
  if(!state.error&&!/^[0-9a-f]{64}$/.test(options?.token??''))state.error='AGBRIO_ADAPTER_TOKEN_REQUIRED';
  if(!state.error){
  state.token=options.token;state.instanceId=crypto.randomUUID();state.phase='REGISTERED';
  registerResourceExpiry(on,state);
  registerManual(on,state);
  registerOwnerRequests(on,state);
  registerCodexWait(on,state);
  registerQuota(on,state);
  }
  on('session.start', async ($, e, next) => {
    await ensurePublisher($,state);
    return next(e);
  });
  on('turn.start', async ($, e, next) => {
    if (e.agentId) return next(e);
    if(!await ensurePublisher($,state))return next(e);
    try{await resumeDeferredTaskNotices($,state);}catch{/* Does not change native turn admission. */}
    if (!nativeId(e.turnId)) throw new Error('AGBRIO_TURN_ID_MISSING');
    state.nativeDecisionTools?.clear();if(state.manualError==='AGBRIO_COMMAND_NATIVE_DECISION_PENDING'){state.manualError=null;void reportManualHealth($,state).catch(()=>{});}state.resourceBusy=true;state.turnId = e.turnId; void emit($, state, 'RUNNING').catch(async error => {noteError(state,error);await report($,state);}); return next(e);
  });
  on('turn.complete', async ($, e, next) => {
    const result = await next(e);
    if (e.agentId) return result;
    if(state.stopped&&(!nativeId(e.turnId)||e.turnId===state.turnId))return result;
    if(!await ensurePublisher($,state))return result;
    state.resourceBusy=false;state.nativeDecisionTools?.clear();if(state.manualError==='AGBRIO_COMMAND_NATIVE_DECISION_PENDING'){state.manualError=null;void reportManualHealth($,state).catch(()=>{});}await releaseOwnerRequests($,state);
    if (e.reason === 'answer' && !e.isAborted) {
      if (!nativeId(e.turnId) || e.turnId!==state.turnId || typeof e.answer!=='string') {void emit($, state,'RESULT_PENDING').catch(async error=>{noteError(state,error);await report($,state);});}
      else if (!e.answer.trim()) {void emit($, state,'EMPTY').catch(async error=>{noteError(state,error);await report($,state);});}
      else if (new TextEncoder().encode(e.answer).length>1_000_000) {void emit($, state,'LIMITED').catch(async error=>{noteError(state,error);await report($,state);});}
      else {void emit($, state, 'COMPLETE', {turnId: e.turnId, text: e.answer, completedAt: await $.clock.now()}).catch(async error => {noteError(state,error);await report($,state);});}
    } else {
      void emit($, state, e.reason === 'aborted' || e.isAborted ? 'INTERRUPTED' : 'FAILED').catch(async error => {noteError(state,error);await report($,state);});
    }
    return result;
  });
  if(state.phase==='CONFIGURATION')return;
  state.nativeDecisionTools=new Set();
  on('classic.PermissionRequest', async ($, e, next) => { if (!e.agent_id&&!e.agentId){state.nativeDecisionTools.add(e.tool_use_id??'permission-unconfirmed');void emit($, state, 'WAITING_DECISION').catch(async error => {noteError(state,error);await report($,state);});} return next(e); }).catch(async ($, e, next) => { if (next.called) throw new Error('AGBRIO_NATIVE_PERMISSION_UNCONFIRMED'); return next(e); });
  on('session.end', async ($, e, next) => { state.epoch++;const delivery=emit($, state, 'SESSION_END'); state.stopped = true; void delivery.catch(async error => {noteError(state,error);await report($,state);}); return next(e); });
}

// Official Mods calls only. No model helper, child session or UI automation.
export async function textHash(text){return Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256',new TextEncoder().encode(text)))).map(v=>v.toString(16).padStart(2,'0')).join('');}
function receiptKey(id){return `agbrio-manual-v1:${id}`;}
async function postReceipt($,state,receipt){
  const result=await $.http.fetch(`${state.origin}/v1/claude-code/receipts`,{method:'POST',headers:{'content-type':'application/json',authorization:`Bearer ${state.token}`},body:JSON.stringify(receipt)});
  if(!result.ok){
    const err=new Error('AGBRIO_RECEIPT_UNCONFIRMED');
    err.httpStatus=Number.isInteger(result.status)?result.status:null;
    err.terminal=[400,404,409].includes(result.status);
    throw err;
  }
}
async function saveReceiptFor($,state,command,status,messageId=null){
  if(!command)return;
  const before=command.receiptChain??Promise.resolve();
  const work=before.catch(()=>{}).then(()=>saveReceiptSerial($,state,command,status,messageId));
  command.receiptChain=work;return work;
}
async function saveReceiptSerial($,state,command,status,messageId=null){
  if(status==='SUBMITTED'&&command.provenSent)return;
  const receipt={requestId:command.requestId,sessionId:command.sessionId,instanceId:command.instanceId,cwd:command.cwd,status,messageId,textSha256:command.textSha256,...(status==='SUBMITTED'?{nativeAttempted:true}:{}),...(command.offerId?{offerId:command.offerId}:{})};
  state.manualReceipt=receipt;
  try{await $.store.set(receiptKey(command.requestId),{fingerprint:command.fingerprint,receipt});}catch{if(status!=='SENT')throw new Error('AGBRIO_RECEIPT_STORAGE_UNAVAILABLE');}
  try{await postReceipt($,state,receipt);if(state.manualReceipt===receipt)state.manualReceipt=null;if(status==='SENT')state.manualError=null;}catch(error){if(error?.terminal&&state.manualReceipt===receipt)state.manualReceipt=null;}
}
async function saveReceipt($,state,status,messageId=null){
  return saveReceiptFor($,state,state.manualActive,status,messageId);
}
export async function flushReceipt($,state){
  for(const r of [...(state.manualPreReceipts??[])]){await postReceipt($,state,r);const i=state.manualPreReceipts.indexOf(r);if(i>=0)state.manualPreReceipts.splice(i,1);}

  if(state.manualReceipt){
    const current=state.manualReceipt;
    try{
      await postReceipt($,state,current);
      if(state.manualReceipt===current)state.manualReceipt=null;
      if(state.manualError==='AGBRIO_RECEIPT_UNCONFIRMED')state.manualError=null;
    }catch(error){
      if(error?.terminal&&state.manualReceipt===current)state.manualReceipt=null;
      throw error;
    }
  }
}
async function rejectBeforeSubmit($,state,command,reason){
  state.manualError=reason;
  if(command&&nativeId(command.requestId)&&nativeId(command.sessionId)&&nativeId(command.instanceId)&&typeof command.cwd==='string'&&/^[a-f0-9]{64}$/.test(command.textSha256??'')){
    const receipt={requestId:command.requestId,sessionId:command.sessionId,instanceId:command.instanceId,cwd:command.cwd,status:'NOT_SENT',messageId:null,textSha256:command.textSha256,reason,nativeAttempted:false,...(command.offerId?{offerId:command.offerId}:{})};
    try{await postReceipt($,state,receipt);}catch{const list=state.manualPreReceipts??=[];if(!list.some(r=>r.requestId===receipt.requestId&&r.offerId===receipt.offerId))list.push(receipt);}
  }
  void reportManualHealth($,state).catch(()=>{});throw Error(reason);
}
export async function acceptManual($,state,command){
  if(!command)return;
  if(!state.identity||state.stopped||!nativeId(command.requestId)||command.sessionId!==state.identity.sessionId||command.instanceId!==state.instanceId||command.cwd!==state.identity.cwd||typeof command.text!=='string'||!command.text.trim()||new TextEncoder().encode(command.text).length>100_000||await textHash(command.text)!==command.textSha256)return rejectBeforeSubmit($,state,command,'AGBRIO_COMMAND_TARGET_INVALID');
  const fingerprint=JSON.stringify([command.sessionId,command.cwd,command.textSha256]);
  const legacyFingerprint=JSON.stringify([command.sessionId,command.instanceId,command.cwd,command.textSha256]);
  const key=receiptKey(command.requestId);let old;
  try{old=await $.store.get(key);}catch{return rejectBeforeSubmit($,state,command,'AGBRIO_COMMAND_STORAGE_WRITE_FAILED');}
  let retired;try{retired=await $.store.get(retiredKey(command.requestId));}catch{return rejectBeforeSubmit($,state,command,'AGBRIO_COMMAND_STORAGE_WRITE_FAILED');}
  if(retired){if(retired.f!==await textHash(fingerprint)||!nativeId(retired.m))throw Error('AGBRIO_COMMAND_REPLAY_CONFLICT');await postReceipt($,state,{requestId:command.requestId,sessionId:command.sessionId,instanceId:command.instanceId,cwd:command.cwd,status:'SENT',messageId:retired.m,textSha256:command.textSha256,...(command.offerId?{offerId:command.offerId}:{})});return;}
  if(old){
    if(old.fingerprint!==fingerprint&&old.fingerprint!==legacyFingerprint)throw Error('AGBRIO_COMMAND_REPLAY_CONFLICT');
    const provedNeverAdmitted=['UNKNOWN','NOT_SENT'].includes(old.receipt?.status)&&!old.receipt?.messageId&&nativeId(command.offerId)&&nativeId(command.retryOfOfferId)&&command.offerId!==command.retryOfOfferId&&old.receipt?.offerId===command.retryOfOfferId;
    if(!provedNeverAdmitted){state.manualReceipt=old.receipt;await flushReceipt($,state);return;}
  }
  await expireManualWriter($,state);const at=await $.clock.now();
  if(state.nativeDecisionTools?.size||state.ownerPending?.size)return rejectBeforeSubmit($,state,command,'AGBRIO_COMMAND_NATIVE_DECISION_PENDING');
  if(command.mode==='STEER'&&(!nativeId(command.expectedTurnId)||command.expectedTurnId!==state.turnId||state.resourceBusy!==true))return rejectBeforeSubmit($,state,command,'AGBRIO_COMMAND_TARGET_INVALID');
  if(state.manualSubmitting)return rejectBeforeSubmit($,state,command,'AGBRIO_COMMAND_WRITER_BUSY');
  if(state.manualActive){const pending=state.manualPending??=[];if(!pending.some(item=>item.requestId===state.manualActive.requestId))pending.push(state.manualActive);state.manualActive=null;}
  const active={...command,fingerprint,provenSent:false,notSent:false};
  const owner={requestId:command.requestId,deadline:at+60_000,expired:false};
  state.manualActive=active;state.manualWriter=owner;state.manualSubmitting=true;
  let entered=false;
  try{
    try{await $.store.set(key,{fingerprint,receipt:{requestId:command.requestId,sessionId:command.sessionId,instanceId:command.instanceId,cwd:command.cwd,status:'UNKNOWN',messageId:null,textSha256:command.textSha256,...(command.offerId?{offerId:command.offerId}:{})}});}catch{active.notSent=true;return await rejectBeforeSubmit($,state,command,'AGBRIO_COMMAND_STORAGE_WRITE_FAILED');}
    if(owner.expired||state.manualWriter!==owner){active.notSent=true;return await rejectBeforeSubmit($,state,command,'AGBRIO_COMMAND_WRITER_BUSY');}
    if(state.nativeDecisionTools?.size||state.ownerPending?.size){active.notSent=true;return await rejectBeforeSubmit($,state,command,'AGBRIO_COMMAND_NATIVE_DECISION_PENDING');}
    if(state.stopped||command.sessionId!==state.identity?.sessionId||command.instanceId!==state.instanceId||command.cwd!==state.identity?.cwd||(command.mode==='STEER'&&(command.expectedTurnId!==state.turnId||state.resourceBusy!==true))){active.notSent=true;return await rejectBeforeSubmit($,state,command,'AGBRIO_COMMAND_TARGET_INVALID');}
    entered=true;active.enteredNative=true;state.manualError=null;void reportManualHealth($,state).catch(()=>{});
    const pending=Promise.resolve($.prompt.submit({text:command.text,...(command.mode==='STEER'?{wait:false}:{})}));pending.catch(()=>{});
    owner.nativeSubmitted=true;
    if(!active.provenSent)await saveReceiptFor($,state,active,'SUBMITTED');
    const result=await pending;
    if(result?.drop&&!active.provenSent)await saveReceiptFor($,state,active,'UNKNOWN');
  }catch(error){if(entered&&!active.provenSent)try{await saveReceiptFor($,state,active,'UNKNOWN');}catch{}throw error;}
  finally{releaseManualWriter(state,owner);if(state.manualActive===active&&(active.provenSent||active.notSent))state.manualActive=null;}
}
export function containsExactPluginSegment(unwrapped,expected){
  if(typeof unwrapped!=='string'||typeof expected!=='string'||!expected)return false;
  if(unwrapped===expected)return true;
  let offset=0;
  while(offset<=unwrapped.length-expected.length){
    const idx=unwrapped.indexOf(expected,offset);
    if(idx<0)return false;
    const end=idx+expected.length;
    const leftOk=idx===0||unwrapped[idx-1]==='\n';
    const rightOk=end===unwrapped.length||unwrapped[end]==='\n';
    if(leftOk&&rightOk)return true;
    offset=idx+1;
  }
  return false;
}
export function registerManual(on,state){
  on('session.append',async($,e,next)=>{
    let inline=null;try{inline=await prepareInlineTaskNotices($,state,e);}catch{/* Preserve the original result; uncertain metadata stays fenced. */}
    const result=await next(inline?.event??e);
    try{await finishInlineTaskNotices($,state,inline,result);}catch{/* Native append remains authoritative. */}
    await appendCodexWait($,state,e,result);
    try{await appendResourceNotice($,state,e,result);}catch{/* resource receipt cannot break native append */}
    try{await appendTaskNotice($,state,e,result);}catch{/* native append remains authoritative */}
    const candidates=[];
    if(state.manualActive)candidates.push(state.manualActive);
    if(Array.isArray(state.manualPending))for(const item of state.manualPending)if(item&&item!==state.manualActive)candidates.push(item);
    if(!candidates.length||e.agentId||!['prompt','delivery'].includes(e.door)||e.origin?.kind!=='plugin'||e.origin.name!=='starling-agents'||!(result?.message?.type==='user'||result?.type==='user'&&result?.message?.role==='user')||!nativeId(result.uuid))return result;
    const content=result.message.content;
    let text;
    if(typeof content==='string')text=content;
    else if(Array.isArray(content)&&content.every(b=>b.type==='text'&&typeof b.text==='string'))text=content.map(b=>b.text).join('');
    else return result;
    const unwrapped=unwrapPluginPrompt(text);
    for(const item of candidates){
      if(item.notSent||!item.enteredNative)continue;
      if(!containsExactPluginSegment(unwrapped,item.text)||await textHash(item.text)!==item.textSha256)continue;
      // A failed receipt transport must never abort/change the user's native row.
      item.provenSent=true;
      if(state.manualWriter?.requestId===item.requestId)releaseManualWriter(state,state.manualWriter);state.manualError=null;void reportManualHealth($,state).catch(()=>{});
      try{await saveReceiptFor($,state,item,'SENT',result.uuid);}catch{}
      if(state.manualActive===item)state.manualActive=null;
      if(Array.isArray(state.manualPending)){
        const idx=state.manualPending.indexOf(item);
        if(idx>=0)state.manualPending.splice(idx,1);
      }
    }
    return result;
  }).catch(async($,e,next)=>{if(next.called)throw new Error('AGBRIO_NATIVE_RECEIPT_UNCONFIRMED');return next(e);});
}
