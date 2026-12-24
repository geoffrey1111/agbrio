// One-shot updater read, using the already bundled Node runtime. No Host RPC.
import { DatabaseSync } from 'node:sqlite';
import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
const uuid = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;
const maxTail = 8 * 1024 * 1024, chunkSize = 65536, maxLine = 262144;
const eventNames = /"(?:task_started|turn_started|task_complete|turn_completed|turn_aborted|task_failed|turn_failed)"/;
/** Every app driven over ACP keeps `<app>:<native id>`; the other two providers have their own prefix. */
const acp = id => {const at=id.indexOf(':'),app=id.slice(0,at);return at>0 && at<id.length-1 && !['claude_code','pi'].includes(app) && /^(?:[a-z]+|added_[A-Za-z0-9_]{1,32})$/.test(app) ? app==='antigravity' && !uuid.test(id.slice(at+1)) ? null : app.startsWith('added_') ? 'ADDED_'+app.slice(6) : app.toUpperCase() : null;};
function root(p) { const v=path.resolve(p).replaceAll('\\', '/').replace(/\/$/, '').toLowerCase();return v.startsWith('//?/') ? v.slice(4) : v; }
function database(p) { const db = new DatabaseSync(p, {readOnly:true}); db.exec('PRAGMA busy_timeout=50'); return db; }
function boundary(line) {
 if (line.length > maxLine) return null;
 const raw = line.toString('utf8'); if (!eventNames.test(raw)) return null;
 let value; try {value=JSON.parse(raw);} catch {return null;}
 if (value.type !== 'event_msg') return null;
 const p=value.payload ?? {}, type=p.type;
 if (type === 'task_started' || type === 'turn_started') return uuid.test(p.turn_id ?? '') ? {state:'RUNNING',turnId:p.turn_id} : {state:'UNCONFIRMED'};
 if (['task_complete','turn_completed','turn_aborted'].includes(type) || (['task_failed','turn_failed'].includes(type) && p.will_retry !== true)) return uuid.test(p.turn_id ?? '') ? {state:'TERMINAL',turnId:p.turn_id} : {state:'UNCONFIRMED'};
 return null;
}
// Read backwards until the newest lifecycle event. Never parse transcript bodies.
function latest(fd, size, stats, limit=maxTail) {
 let position=size, scanned=0, carry=Buffer.alloc(0), discardRight=true;
 const ended=new Set();let ambiguous=false;
 const accept=found=>{if(!found)return null;if(found.state==='TERMINAL'){ended.add(found.turnId);return null;}if(found.state==='UNCONFIRMED'){ambiguous=true;return null;}return ended.has(found.turnId)?{state:'TERMINAL'}:ambiguous?{state:'UNCONFIRMED'}:found;};
 while (position>0 && scanned<limit) {
  const length=Math.min(chunkSize, position, limit-scanned);position-=length;scanned+=length;
  const block=Buffer.allocUnsafe(length);const count=fs.readSync(fd,block,0,length,position);stats.bytesRead+=count;
  if (count!==length) return {state:'UNCONFIRMED'};
  const data=carry.length ? Buffer.concat([block,carry]) : block;let end=data.length;
  if (discardRight) {end=data.lastIndexOf(10);if(end<0){carry=Buffer.alloc(0);continue;}discardRight=false;}
  while(end>0) {
   const start=data.lastIndexOf(10,end-1);if(start<0) break;
   const found=accept(boundary(data.subarray(start+1,end)));if(found) return found;end=start;
  }
  carry=data.subarray(0,end);
  if(carry.length>maxLine){carry=Buffer.alloc(0);discardRight=true;}
  if(position===0 && carry.length){const found=accept(boundary(carry));if(found)return found;}
 }
 return {state:'UNCONFIRMED'};
}
export function readActive(profile, home) {
 const stats={bytesRead:0};const profileDb=database(profile);let native,canonical;
 try{canonical=fs.realpathSync.native(home);native=database(path.join(canonical,'state_5.sqlite'));}catch{native=null;}
 try {
  const rows=profileDb.prepare("SELECT thread_id,label,cwd,json_extract(snapshot_json,'$.state') AS snapshot_state,json_extract(snapshot_json,'$.turnId') AS snapshot_turn,checked_at,error_code FROM codex_watches WHERE NOT EXISTS(SELECT 1 FROM watch_removed_items WHERE kind='WATCH' AND id=codex_watches.thread_id)").all();
  const lookup=native?.prepare('SELECT cwd,rollout_path FROM threads WHERE id=?');const running=[],unconfirmed=[];
  const pending=profileDb.prepare('SELECT status FROM watch_replies WHERE id=? AND thread_id=?');
  for(const watch of rows) {
   const provider=acp(watch.thread_id);
   if(provider) {
    try {
     const snapshot={state:watch.snapshot_state,turnId:watch.snapshot_turn};if(!['RUNNING','ACTION_REQUIRED'].includes(snapshot.state))continue;
     const replyId=typeof snapshot.turnId==='string' && snapshot.turnId.startsWith('managed:acp-agent:') ? snapshot.turnId.slice('managed:acp-agent:'.length) : '';
     if(!uuid.test(replyId)||watch.error_code||pending.get(replyId,watch.thread_id)?.status!=='SENDING')throw Error('unconfirmed');
     running.push({provider,state:snapshot.state,threadId:watch.thread_id,turnId:snapshot.turnId,turnIdKind:'AGBRIO_ACP_OBSERVATION',label:watch.label.slice(0,80),basis:'PERSISTED_ACP_PENDING_PROMPT',observedAt:watch.checked_at});
    }catch {unconfirmed.push({threadId:watch.thread_id,errorCode:'ACP_SNAPSHOT_UNCONFIRMED'});}
    continue;
   }
   if(!uuid.test(watch.thread_id))continue;
   let fd;
   try {
    const indexed=lookup?.get(watch.thread_id);if(!indexed || root(indexed.cwd)!==root(watch.cwd))throw Error('NATIVE_IDENTITY_UNCONFIRMED');
    const file=fs.realpathSync.native(indexed.rollout_path);const relative=path.relative(canonical,file);
    if(path.isAbsolute(relative)||relative.startsWith('..'+path.sep)||!['sessions','archived_sessions'].includes(relative.split(path.sep)[0])||path.extname(file)!=='.jsonl')throw Error('NATIVE_SOURCE_OUTSIDE_HOME');
    fd=fs.openSync(file,'r');const stat=fs.fstatSync(fd);if(!stat.isFile())throw Error('NATIVE_SOURCE_NOT_FILE');
    const head=Buffer.alloc(Math.min(65536,stat.size));const n=fs.readSync(fd,head,0,head.length,0);stats.bytesRead+=n;const newline=head.indexOf(10);
    if(newline<0)throw Error('NATIVE_METADATA_UNCONFIRMED');const meta=JSON.parse(head.subarray(0,newline).toString('utf8'));
    if(meta.type!=='session_meta'||meta.payload?.id!==watch.thread_id||root(meta.payload?.cwd ?? '')!==root(watch.cwd))throw Error('NATIVE_IDENTITY_UNCONFIRMED');
    // A long live round can start well beyond the historical tail budget.
    // The saved state only chooses the read budget; native events still decide.
    const liveHint=['RUNNING','ACTION_REQUIRED'].includes(watch.snapshot_state) && uuid.test(watch.snapshot_turn ?? '');
    const state=latest(fd,stat.size,stats,liveHint?stat.size:maxTail);
    if(state.state==='RUNNING')running.push({provider:'CODEX',state:'RUNNING',threadId:watch.thread_id,turnId:state.turnId,turnIdKind:'NATIVE_CODEX_TURN',label:watch.label.slice(0,80),basis:'NATIVE_TASK_STARTED_WITHOUT_LATER_TERMINAL'});
    else if(state.state==='UNCONFIRMED')unconfirmed.push({threadId:watch.thread_id,errorCode:'NATIVE_TAIL_UNCONFIRMED'});
   }catch(e) {const allowed=['NATIVE_IDENTITY_UNCONFIRMED','NATIVE_SOURCE_OUTSIDE_HOME','NATIVE_SOURCE_NOT_FILE','NATIVE_METADATA_UNCONFIRMED'];unconfirmed.push({threadId:watch.thread_id,errorCode:allowed.includes(e.message)?e.message:(['ENOENT','EACCES','EPERM'].includes(e.code)?e.code:e.name==='SyntaxError'?'NATIVE_METADATA_PARSE_FAILED':'NATIVE_SOURCE_UNCONFIRMED')});}
   finally{if(fd!==undefined)fs.closeSync(fd);}
  }
  return {runningConversations:running,unconfirmedConversations:unconfirmed,checkedAt:Date.now(),registeredCodexCount:rows.filter(w=>uuid.test(w.thread_id)).length,registeredAgyCount:rows.filter(w=>w.thread_id.startsWith('antigravity:')).length,bytesRead:stats.bytesRead};
 }finally{native?.close();profileDb.close();}
}
if(process.argv[1] && import.meta.url===pathToFileURL(path.resolve(process.argv[1])).href) {
 try {if(process.argv.length!==4)throw Error('arguments');console.log(JSON.stringify(readActive(process.argv[2],process.argv[3])));}
 catch {console.log(JSON.stringify({errorCode:'UPDATE_ACTIVE_READ_UNAVAILABLE'}));process.exitCode=1;}
}
