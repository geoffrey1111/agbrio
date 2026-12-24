import {readAndClearPush} from '../../mobile/readPush';
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { codexApi } from "../codex/api";
import { request } from "../../mobile/api";
import type { NotificationApi } from "./CodexNotifications";
import { desktopWatchChatApi, webWatchChatApi } from "./watchChatApi";
import {readModels} from "./readModelCache";
export function cachedNotificationApi(raw:NotificationApi):NotificationApi {
 const update=async<T>(work:()=>Promise<T>)=>{const value=await work();readModels.invalidate("notifications:");return value;};
 const updateWatch=async<T>(id:string,enabled:boolean,work:()=>Promise<T>)=>{
  const result=await work();const previous=readModels.peek<Awaited<ReturnType<NotificationApi['watches']>>>("notifications:watches");
  const shownAt=result&&typeof result==="object"&&"shownAt" in result&&typeof result.shownAt==="number"?result.shownAt:undefined;
  if(previous)readModels.put("notifications:watches",previous.map(w=>w.threadId===id?{...w,enabled,...(shownAt?{shownAt}:{})}:w));
  // A failed follow-up read must not misreport an acknowledged pause/resume as
  // failed. Keep that acknowledged state and let the read clock retry.
  try{await readModels.refresh("notifications:watches",raw.watches,5000,{supersede:true});}catch{/* last acknowledged state remains */}
  return result;
 };
 return {...raw,cachedEvent:id=>readModels.peek(`notifications:event:${id}`),cachedWatches:()=>readModels.peek("notifications:watches"),cachedFeed:()=>readModels.peek("notifications:feed"),subscribe:fn=>{const a=readModels.subscribe("notifications:watches",fn),b=readModels.subscribe("notifications:feed",fn);return()=>{a();b();};},
  refreshWatches:()=>readModels.refresh("notifications:watches",raw.watches,5000),
  watches:()=>readModels.read("notifications:watches",raw.watches),feed:after=>after?raw.feed(after):readModels.read("notifications:feed",()=>raw.feed(0)),event:id=>readModels.read(`notifications:event:${id}`,()=>raw.event(id),30000),
  enable:id=>updateWatch(id,true,()=>raw.enable(id)),show:raw.show?id=>updateWatch(id,true,()=>raw.show!(id)):undefined,pause:id=>updateWatch(id,false,()=>raw.pause(id)),remove:raw.remove?(...args)=>update(()=>raw.remove!(...args)):undefined,
  markSeen:raw.markSeen?id=>update(()=>raw.markSeen!(id)):undefined,markRead:raw.markRead?id=>update(()=>raw.markRead!(id)):undefined,markThreadRead:raw.markThreadRead?(id,upTo)=>update(()=>raw.markThreadRead!(id,upTo)):undefined,
 };
}
export const desktopNotificationApi:NotificationApi=cachedNotificationApi({
 creation:{options:()=>invoke("owner_conversation_creation",{input:{action:"OPTIONS"}}),create:input=>invoke("owner_conversation_creation",{input:{action:"CREATE",input}}),receipt:requestId=>invoke("owner_conversation_creation",{input:{action:"RECEIPT",requestId}})},
 markSeen:sequence=>invoke("codex_watch_mark_seen",{sequence}),
 markRead:sequence=>invoke("codex_watch_mark_read",{sequence}),
 markThreadRead:(threadId,upToSequence)=>invoke("codex_watch_mark_thread_read",{threadId,upToSequence:upToSequence??null}),
 chat:desktopWatchChatApi,
 delivery:{desktop:true,settings:()=>invoke("codex_delivery_settings"),command:input=>(input as {action?:string})?.action==="AUTHORIZE_DESKTOP"?invoke("codex_request_desktop_notifications"):invoke("codex_delivery_command",{input})},
 onOpen:async callback=>{const dispose=await listen<number>("codex-notification-open",e=>callback(e.payload));try{const pending=await invoke<number|null>("codex_notification_navigation");if(pending!==null)callback(pending);return dispose;}catch(e){dispose();throw e;}},
 webUrl:()=>invoke("codex_notifications_web_url"),
 remove:(kind,id,removed)=>invoke("codex_watch_remove",{kind,id,removed}),archived:()=>invoke("codex_watch_archived"),unloadIdleAgy:idleMinutes=>invoke("antigravity_unload_idle",{idleMinutes:idleMinutes??0}),watches:()=>invoke("codex_watch_list"),connect:()=>codexApi.connect(),threads:()=>invoke("codex_watch_candidates"),enable:threadId=>invoke("codex_watch_enable",{threadId}),show:threadId=>invoke("codex_watch_show",{threadId}),pause:threadId=>invoke("codex_watch_pause",{threadId}),feed:after=>invoke("codex_watch_feed",{after}),event:sequence=>invoke("codex_watch_event",{sequence}),
});
function command<T>(body:unknown){return request<T>("/codex-watches",{method:"POST",body:JSON.stringify(body)});}
export const webNotificationApi:NotificationApi=cachedNotificationApi({
 creation:{options:()=>request("/conversation-creation",{method:"POST",body:JSON.stringify({action:"OPTIONS"})}),create:input=>request("/conversation-creation",{method:"POST",body:JSON.stringify({action:"CREATE",input})}),receipt:requestId=>request("/conversation-creation",{method:"POST",body:JSON.stringify({action:"RECEIPT",requestId})})},
 markSeen:sequence=>command({action:"MARK_SEEN",sequence}),
 markRead:sequence=>readAndClearPush(()=>command({action:"MARK_READ",sequence}),(_d,u)=>Number(u.searchParams.get("event"))===sequence),
 markThreadRead:(threadId,upToSequence)=>readAndClearPush(()=>command({action:"MARK_THREAD_READ",threadId,...(upToSequence===undefined?{}:{upToSequence})}),async(d,u)=>{const seq=Number(d.sequence??u.searchParams.get("event"));if(!Number.isSafeInteger(seq)||seq<=0||upToSequence!==undefined&&seq>upToSequence)return false;return (d.threadId??(await request<{threadId:string}>(`/codex-watches/events/${seq}`)).threadId)===threadId;}),
 chat:webWatchChatApi,
 delivery:{desktop:false,settings:()=>request("/codex-watches/delivery"),command:input=>request("/codex-watches/delivery",{method:"POST",body:JSON.stringify(input)})},
 webUrl:async()=>`${location.origin}/mobile/notifications`,
 remove:(kind,id,removed)=>command({action:"REMOVE",kind,id,removed}),archived:()=>command({action:"ARCHIVED"}),unloadIdleAgy:idleMinutes=>command({action:"UNLOAD_IDLE_ANTIGRAVITY",idleMinutes:idleMinutes??0}),watches:()=>request("/codex-watches"),connect:()=>command({action:"CONNECT"}),threads:()=>command({action:"THREADS"}),enable:threadId=>command({action:"ENABLE",threadId}),show:threadId=>command({action:"SHOW",threadId}),pause:threadId=>command({action:"PAUSE",threadId}),feed:after=>request(`/codex-watches/events?after=${after}`),event:sequence=>request(`/codex-watches/events/${sequence}`),
});
