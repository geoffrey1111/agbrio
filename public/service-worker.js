// Cache only the public application shell. Never cache API, auth, messages,
// attachments or redirected Access/login pages. A tunnel 5xx gets the shell
// with a reconnect screen; it does not grant offline authenticated access.
// Isolate this corrected layout from still-running legacy workers. They must
// not overwrite its HTML while committing an older background refresh.
const SHELL_CACHE = "aiwr-public-shell-v13";
const SHELL_KEY = "/mobile";
const NATIVE_PREFERENCE_CACHE="agbrio-client-preferences-v1",NATIVE_ASSET_CACHE="agbrio-native-navigation-v1";
function nativeRelayAsset(url){return url.origin===self.location.origin&&["/mobile/native-open.html","/native-notification.js"].includes(url.pathname);}
async function nativeNotificationTarget(target,data){
  const sequence=target.searchParams.get("event");
  if(target.pathname!=="/mobile/notifications"||target.searchParams.size!==1||!sequence||!/^[1-9][0-9]{0,15}$/.test(sequence)||
     !Number.isSafeInteger(Number(sequence))||Number(sequence)<=0||data?.sequence!==Number(sequence))return target;
  try{
    const cache=await caches.open(NATIVE_PREFERENCE_CACHE),saved=await cache.match("/agbrio-native-navigation-preference");
    if(!saved||(await saved.json()).enabled!==true)return target;
    return new URL(`/mobile/native-open.html?event=${sequence}`,self.location.origin);
  }catch{return target;}
}
let shellCommit=Promise.resolve();
function olderRevision(next,previous){const parse=s=>s?.match(/^(\d{4})\.(\d{2})\.(\d{2})-(\d+)$/)?.slice(1).map(Number);const a=parse(next),b=parse(previous);if(!a||!b)return false;for(let i=0;i<a.length;i++){if(a[i]!==b[i])return a[i]<b[i];}return false;}
function commitShell(cache,response,html,signal){const work=shellCommit.then(async()=>{const previous=await cache.match?.(SHELL_KEY);if(previous){const old=shellIdentity(await previous.text());if(olderRevision(shellIdentity(html).revision,old.revision))return old;}if(signal.aborted)throw Error("connection timeout");await cache.put(SHELL_KEY,response.clone());return shellIdentity(html);});shellCommit=work.catch(()=>undefined);return work;}
function shellResponse(response) { return response.ok && !response.redirected && (response.headers.get("content-type") || "").includes("text/html"); }
function staticAsset(url) { return url.origin === self.location.origin && (url.pathname.startsWith("/assets/") || url.pathname.startsWith("/fonts/") || url.pathname.startsWith("/avatars/") || ["/icon.ico","/manifest.webmanifest"].includes(url.pathname)); }
async function withDeadline(work,timeout=8000) {
  const abort = new AbortController();let timer;
  const deadline = new Promise((_,reject) => {timer=setTimeout(()=>{abort.abort();reject(new Error("connection timeout"));},timeout);});
  try { return await Promise.race([work(abort.signal),deadline]); } finally { clearTimeout(timer); }
}
async function fetchNavigation(request) {
  return withDeadline(async signal => {
    // Cached navigation responses must not feed back through the HTTP cache
    // and overwrite a newer shell. The foreground still uses Cache Storage.
    const response = await fetch(request,{signal,cache:"no-store"});
    if (!shellResponse(response)) return response;
    // Include body consumption in the timeout: headers alone are not a page.
    const bytes = await response.arrayBuffer();
    return new Response(bytes,{status:response.status,statusText:response.statusText,headers:response.headers});
  });
}
async function prepareShell(response) {
  return withDeadline(async signal => {
    const next = response || await fetch(SHELL_KEY,{credentials:"same-origin",cache:"no-store",signal});
    return await cacheShell(next,signal);
  },30000);
}
async function cacheShell(response,signal) {
  if(response.status===401||response.status===403||response.redirected)throw new Error("AUTH");
  if (!shellResponse(response)) throw new Error("invalid shell response");
  const html = await response.clone().text();
  const cache = await caches.open(SHELL_CACHE);
  // Only Vite's same-origin asset links; no arbitrary URLs from page content.
  let paths = [...html.matchAll(/(?:src|href)=["'](\/assets\/[^"']+)["']/g)].map(match => match[1]);
  const manifest=html.match(/name="aiwr-shell-assets" content="(\/assets\/[A-Za-z0-9_-]+\.json)"/);
  if(!manifest)throw new Error("invalid shell identity");
  const previous=await cache.match?.(SHELL_KEY);
  if(manifest&&previous){
    const old=await previous.clone().text();
    const oldManifest=old.match(/name="aiwr-shell-assets" content="(\/assets\/[A-Za-z0-9_-]+\.json)"/);
    if(oldManifest?.[1]===manifest[1]){
      // This version's complete graph was already committed with its HTML.
      // Avoid re-downloading the full app on every warm open, competing with
      // live auth and message requests. Inline public-shell changes still update.
      if(signal.aborted)throw new Error("connection timeout");
      return await commitShell(cache,response,html,signal);
    }
  }
  if(manifest){
    const response=await fetch(manifest[1],{credentials:"same-origin",cache:"no-cache",signal});
    if(!response.ok||response.redirected)throw new Error("shell manifest unavailable");
    const declared=await response.json();
    if(!Array.isArray(declared)||declared.length>64||declared.some(path=>typeof path!=="string"||!/^\/assets\/[A-Za-z0-9_.-]+\.(js|css)$/.test(path)))throw new Error("invalid shell manifest");
    paths=[...paths,...declared];
  }
  const resources = await Promise.all([...new Set(paths)].map(async path => {
    const cached=await cache.match?.(path);
    const asset = cached&&cached.ok&&!cached.redirected&&!(cached.headers.get('content-type')||'').includes('text/html')?cached:await fetch(path, {credentials:"same-origin",cache:"force-cache",signal});
    if (!asset.ok || asset.redirected || (asset.headers.get('content-type')||'').includes('text/html')) throw new Error("shell asset unavailable");
    return [path,asset];
  }));
  for (const [path,asset] of resources) {if(signal.aborted)throw new Error("connection timeout");await cache.put(path,asset);}
  if(signal.aborted)throw new Error("connection timeout");
  return await commitShell(cache,response,html,signal);
}
function shellIdentity(html){return {manifest:html.match(/name="aiwr-shell-assets" content="(\/assets\/[A-Za-z0-9_-]+\.json)"/)?.[1]??null,revision:html.match(/name="aiwr-shell-revision" content="([0-9.-]+)"/)?.[1]??null};}
// Resume is not navigation on iOS. Refresh the complete public graph on request;
// leave reload, private data, pairing and in-flight operations to the page.
self.addEventListener("message",event=>{
 const data=event.data;
 if(data?.type!=="AIWR_CHECK_SHELL"||typeof data.id!=="string"||data.id.length>100)return;
 event.waitUntil((async()=>{try{const shell=await prepareShell();if(!shell?.manifest)throw Error("shell unavailable");event.ports?.[0]?.postMessage({type:"AIWR_SHELL_READY",id:data.id,...shell});}catch(error){const message=String(error);const reason=/AUTH/.test(message)?"AUTH":/timeout/i.test(message)?"TIMEOUT":/identity/i.test(message)?"IDENTITY":"NETWORK";event.ports?.[0]?.postMessage({type:"AIWR_SHELL_UNAVAILABLE",id:data.id,reason});}})());
});
self.addEventListener("fetch", event => {
  const request = event.request, url = new URL(request.url);
  if (request.method !== "GET" || url.origin !== self.location.origin) return;
  if (request.mode === "navigate" && ["/mobile","/mobile/notifications"].includes(url.pathname)) {
    // Reuse the public shell immediately; live auth still gates every private
    // view/API. Keep the exact navigation URL (including notification event).
    const refreshed=fetchNavigation(request);
    event.waitUntil(refreshed.then(response=>shellResponse(response)?prepareShell(response.clone()):undefined).catch(()=>undefined));
    event.respondWith((async () => {
      const cached=await caches.match(SHELL_KEY,{cacheName:SHELL_CACHE});
      if(cached)return cached;
      let response;
      try { response = await refreshed; } catch { /* Initial offline install. */ }
      return response || new Response("Router 暂时无法连接，请稍后重试。",{status:503,headers:{"content-type":"text/plain; charset=utf-8"}});
    })());
  } else if(nativeRelayAsset(url)) {
    // Tiny opt-in navigation page; never cache login/Access pages, private APIs
    // or notification contents. No prefetch or polling for ordinary PWA users.
    event.respondWith((async()=>{
      const cache=await caches.open(NATIVE_ASSET_CACHE),cached=await cache.match(url.pathname);
      if(cached)return cached;
      return withDeadline(async signal=>{
        const response=await fetch(request,{signal,cache:"no-store"});
        const marker=url.pathname.endsWith(".html")?'name="agbrio-native-relay" content="1"':'/* agbrio-native-relay-v1 */';
        if(response.ok&&!response.redirected){const body=await response.clone().text();if(body.length<=32000&&body.includes(marker))await cache.put(url.pathname,response.clone());}
        return response;
      });
    })());
  } else if (staticAsset(url)) {
    event.respondWith((async () => {
      const cache = await caches.open(SHELL_CACHE), cached = await cache.match(request);
      if (cached) return cached;
      const response = await fetch(request);
      if (response.ok && !response.redirected) await cache.put(request,response.clone());
      return response;
    })());
  }
});
self.addEventListener("install", event => {
  // Replace a legacy worker as soon as the owner opens the PWA once after an
  // upgrade.  The script contains no reply content and retains the same scope.
  event.waitUntil((async () => {
    try { await prepareShell(); } catch { /* Existing shell survives a temporary outage. */ }
    await self.skipWaiting();
  })());
});
self.addEventListener("activate", event => {
  event.waitUntil(clients.claim());
});

self.addEventListener("push", event => {
  let data = {};
  try { data = event.data ? event.data.json() : {}; } catch {
    data = event.data && event.data.text() === "AI_WORK_ROUTER_WEB_PUSH_V1_OK" ? { type: "test" } : {};
  }
  const workstreamId = typeof data.workstreamId === "string" ? data.workstreamId : "";
  const observationId = typeof data.observationId === "string" ? data.observationId : "";
  const workstreamName = typeof data.workstreamName === "string" && data.workstreamName.trim() ? data.workstreamName.trim().slice(0, 120) : "Workstream";
  const provider = data.type === "codex_reply" ? "Codex" : "ChatGPT";
  const watch = data.type === "codex_watch";
  const sequence = Number.isSafeInteger(data.sequence) && data.sequence > 0 ? data.sequence : null;
  const label = typeof data.label === "string" && data.label.trim() ? data.label.trim().slice(0, 120) : "Codex 对话";
  const conversationName = typeof data.conversationName === "string" && data.conversationName.trim() ? data.conversationName.trim().slice(0,120) : workstreamName;
  const title = watch ? label : data.type === "test" ? "通知通道测试" : conversationName;
  const target = watch ? `/mobile/notifications${sequence ? `?event=${sequence}` : ""}` : workstreamId ? `/mobile?workstream=${encodeURIComponent(workstreamId)}${observationId ? `&reply=${encodeURIComponent(observationId)}` : ""}` : "/mobile";
  event.waitUntil((async () => {
    await self.registration.showNotification(title, {
      body: watch ? `${data.state === "ACTION_REQUIRED" ? "需要你确认或回答" : data.state === "FAILED" ? "执行失败" : data.state === "TEST" ? "通知通道测试" : "新结果已到达"}` : data.type === "test" ? "AI_WORK_ROUTER_WEB_PUSH_V1_OK" : `${provider} 有新回复`,
      data: { target, threadId: typeof data.threadId === "string" ? data.threadId : null, sequence },
      tag: watch ? `codex-watch-${data.eventId || sequence || "test"}` : observationId ? `${provider.toLowerCase()}-reply-${observationId}` : `${provider.toLowerCase()}-reply`
    });
    // A receipt is meaningful only for a real persisted observation. It is a
    // Service Worker rendering receipt, not proof that iOS surfaced a banner
    // or that the owner saw it.
    if (!watch && workstreamId && observationId) {
      await fetch("/v1/mobile/push/rendered", {
        method: "POST",
        credentials: "same-origin",
        headers: { "content-type": "application/json" },
        body: JSON.stringify({ workstreamId, observationId })
      }).catch(() => undefined);
    }
  })());
});
self.addEventListener("notificationclick", event => {
  event.notification.close();
  const requested = event.notification.data && event.notification.data.target || "/mobile";
  let target = new URL(requested, self.location.origin);
  if (target.origin !== self.location.origin || !["/mobile", "/mobile/notifications"].includes(target.pathname)) {
    target = new URL("/mobile", self.location.origin);
  }
  event.waitUntil((async () => {
    target=await nativeNotificationTarget(target,event.notification.data);
    const windows = await clients.matchAll({ type: "window", includeUncontrolled: true });
    const existing = windows.find(windowClient => {
      try {
        const location = new URL(windowClient.url);
        return location.origin === target.origin && (["/mobile", "/mobile/notifications"].includes(location.pathname)||
          target.pathname==="/mobile/native-open.html"&&location.pathname==="/mobile/native-open.html");
      } catch {
        return false;
      }
    });
    if (existing) {
      // Warm PWA navigation is an intent, not a document reload. Wait for the
      // mounted application to accept it; old workers/pages retain exact-URL fallback.
      const watchSequence=target.searchParams.get("event");
      const warmWatch=target.pathname==="/mobile/notifications"&&watchSequence&&/^[1-9]\d*$/.test(watchSequence)&&Number.isSafeInteger(Number(watchSequence));
      if(((target.pathname==="/mobile"&&target.searchParams.get("workstream"))||warmWatch)&&typeof existing.postMessage==="function"&&typeof MessageChannel!=="undefined"){
        try{await existing.focus();}catch{/* Exact-URL fallback remains available. */}
        const accepted=await new Promise(resolve=>{
          const channel=new MessageChannel();let timer;
          const finish=value=>{clearTimeout(timer);channel.port1.close();channel.port2.close();resolve(value);};
          channel.port1.onmessage=message=>finish(message.data?.accepted===true);
          timer=setTimeout(()=>finish(false),1000);
          try{existing.postMessage({type:warmWatch?"AGBRIO_OPEN_WATCH":"AGBRIO_OPEN_BRIDGE",target:target.href},[channel.port2]);}catch{finish(false);}
        });
        if(accepted)return;
      }
      try {
        const client = await existing.navigate(target.href);
        if (client) {
          await client.focus();
          return;
        }
      } catch {
        // iOS may reject navigation of an existing standalone client.  Fall
        // through to its documented open-window path with the same exact URL.
      }
    }
    await clients.openWindow(target.href);
  })());
});
