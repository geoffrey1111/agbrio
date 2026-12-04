'use strict';
// Separate scope/cache only. Never subscribes to push or modifies the root SW.
const CACHE='agbrio-native-navigation-probe-1204',KEY=new URL('probe-log',self.location.href).href;
async function record(kind,result){const cache=await caches.open(CACHE),old=await cache.match(KEY);let rows=old?await old.json():[];rows.push({at:new Date().toISOString(),kind,result});await cache.put(KEY,new Response(JSON.stringify(rows.slice(-20)),{headers:{'content-type':'application/json'}}));}
self.addEventListener('install',event=>event.waitUntil(self.skipWaiting()));
self.addEventListener('activate',event=>event.waitUntil(self.clients.claim()));
self.addEventListener('notificationclick',event=>{
 event.notification.close();const data=event.notification.data||{};
 event.waitUntil((async()=>{
  try{
   const relay=new URL(data.relay),fallback=new URL(data.fallback,self.location.origin),native=new URL(data.native);
   if(relay.origin!==self.location.origin||!relay.pathname.startsWith(new URL(self.registration.scope).pathname)||
      fallback.origin!==self.location.origin||!['/mobile','/mobile/notifications'].includes(fallback.pathname)||native.protocol!=='agbrio:'||
      !['sessions','notifications'].includes(native.hostname)||native.username||native.password||native.port||native.search||native.hash)throw Error('PROBE_TARGET_REFUSED');
   // Attempt navigation before Cache Storage I/O so logging does not consume
   // the notification click's transient user activation.
   let result;
   try{result=await self.clients.openWindow(data.mode==='direct'?native.href:relay.href);}
   catch(error){try{await self.clients.openWindow(fallback.href);}finally{await record('notificationclick',data.mode==='direct'?'direct':'relay');await record('openWindow-rejected',error.name);}return;}
   await record('notificationclick',data.mode==='direct'?'direct':'relay');
   await record('openWindow',result?'window-client':'null-unknown');
  }catch(error){await record('probe-refused',error.name);}
 })());
});
