'use strict';
const $=id=>document.getElementById(id),params=new URLSearchParams(location.search);
const CACHE='agbrio-native-navigation-probe-1204',KEY=new URL('probe-log',location.href).href;
let registration,target;
function routes(){
 const kind=$('kind').value,id=$('identity').value.trim(),item=$('item').value.trim();
 if(!id||id.length>512||/[\x00-\x20/\\]/.test(id))throw Error('标识无效');
 if(kind==='notifications'&&!/^[1-9][0-9]{0,15}$/.test(id))throw Error('通知编号无效');
 if(item&&(item.length>512||/[\x00-\x20/\\]/.test(item)))throw Error('消息标识无效');
 const native=kind==='notifications'?`agbrio://notifications/${id}`:`agbrio://sessions/${encodeURIComponent(id)}${item?`/messages/${encodeURIComponent(item)}`:''}`;
 const fallback=kind==='notifications'?`/mobile/notifications?event=${id}`:'/mobile';
 const relay=new URL('index.html',location.href);relay.search=new URLSearchParams({kind,id,item,relay:'1'}).toString();
 return{native,fallback,relay:relay.href};
}
async function record(kind,result){const cache=await caches.open(CACHE);const previous=await cache.match(KEY);let rows=previous?await previous.json():[];rows.push({at:new Date().toISOString(),kind,result});await cache.put(KEY,new Response(JSON.stringify(rows.slice(-20)),{headers:{'content-type':'application/json'}}));}
async function prepare(){
 target=routes();$('native').href=target.native;$('fallback').href=target.fallback;
 for(const id of ['native','automatic','direct','relay'])$(id).hidden=false;
 $('status').textContent=`通知权限：${typeof Notification==='undefined'?'不可用':Notification.permission}；已准备只读导航。`;
 registration=await navigator.serviceWorker.register('worker.js',{scope:'./',updateViaCache:'none'});
 if(!registration.active)await new Promise((resolve,reject)=>{const w=registration.installing||registration.waiting;if(!w)return reject(Error('验证 worker 未激活'));const timer=setTimeout(()=>{w.removeEventListener('statechange',check);reject(Error('验证 worker 激活超时'));},10000);function check(){if(w.state==='activated'){clearTimeout(timer);w.removeEventListener('statechange',check);resolve();}}w.addEventListener('statechange',check);check();});
}
function report(error){$('status').textContent=error.name?`${error.name}: ${error.message}`:String(error);}
$('prepare').onclick=()=>prepare().catch(report);
$('native').onclick=()=>{void record('manual-native-link','clicked').catch(report);};
$('automatic').onclick=()=>{try{location.href=target.native;void record('automatic-relay','attempted').catch(report);}catch(e){report(e);}};
for(const mode of ['direct','relay'])$(mode).onclick=async()=>{try{
 if(!registration?.active)throw Error('请先准备导航');
 if(typeof Notification==='undefined'||Notification.permission!=='granted')throw Error('请从已有通知权限的主屏幕 PWA 打开本页；本页不会申请权限');
 await registration.showNotification('Agbrio 跳转验证',{body:mode==='direct'?'合成通知：尝试直接打开原生 App':'合成通知：打开同源中转页',tag:`agbrio-native-probe-${mode}`,data:{mode,native:target.native,relay:target.relay,fallback:target.fallback}});
 await record('synthetic-notification',mode);$('status').textContent='合成通知已交给系统；尚未确认锁屏显示或原生跳转。';
 }catch(e){report(e);}};
$('results').onclick=async()=>{try{const cache=await caches.open(CACHE),response=await cache.match(KEY);$('output').textContent=response?JSON.stringify(await response.json(),null,2):'暂无记录';}catch(e){report(e);}};
if(params.has('id')){
 $('kind').value=params.get('kind')==='notifications'?'notifications':'sessions';$('identity').value=params.get('id')||'';$('item').value=params.get('item')||'';
 $('status').textContent='已从链接带入导航标识；尚未准备。';
 if(params.get('relay')==='1')prepare().then(()=>{location.href=target.native;void record('relay-page','loaded').catch(report);}).catch(report);
}else $('status').textContent='链接未带入导航标识；请填写后准备。';
