import {invoke} from "@tauri-apps/api/core";
import {request} from "../../mobile/api";
import type {BridgeRole,RoleActivity,AssistantProcessed} from "./RoleBridgePanel";
import {readModels, type ReadModelCache} from "./readModelCache";
/** Transport T4: actionable handoffs under the current binding (absent until deployed). */
export type PendingHandoff={id:string;sourceObservationId:string;sourceRole:string;status:"READY"|"APPROVED"|"UNPREPARED";bindingRevision:number};
export type BridgeActivity={readyHandoffs?:PendingHandoff[];lastMessageAt?:number|null;assistantProcessed?:AssistantProcessed|null;workstreamId:string;bindingRevision:number;unreadCount?:number;latestRole?:BridgeRole|null;sides:RoleActivity[]};
export type BridgeActivityApi=((workstreamIds:string[])=>Promise<BridgeActivity[]>) & {
 refresh?:(ids:string[])=>Promise<BridgeActivity[]>;
 cached?:(ids:string[])=>BridgeActivity[]|undefined;
 observedAt?:(ids:string[])=>number;
 subscribe?:(ids:string[],listener:()=>void)=>()=>void;
};
export function cachedBridgeActivity(loader:BridgeActivityApi, cache:ReadModelCache=readModels):BridgeActivityApi{
 const key=(ids:string[])=>`bridge-activity:${JSON.stringify([...new Set(ids)].sort())}`;
 return Object.assign((ids:string[])=>cache.read(key(ids),()=>loader(ids),5000),{
  refresh:(ids:string[])=>cache.refresh(key(ids),()=>loader(ids),5000,{supersede:true}),
  cached:(ids:string[])=>cache.peek<BridgeActivity[]>(key(ids)),
  observedAt:(ids:string[])=>cache.observedAt(key(ids)),
  subscribe:(ids:string[],listener:()=>void)=>cache.subscribe(key(ids),listener),
 });
}
export const desktopBridgeActivity=cachedBridgeActivity(workstreamIds=>invoke("bridge_directory_activity",{workstreamIds}));
export const webBridgeActivity=cachedBridgeActivity(workstreamIds=>request("/bridge-activity",{method:"POST",body:JSON.stringify({workstreamIds})}));
export {activityPhase,focusedBridgeActivity,bridgeReviewAttention,assistantProcessedVisible} from './bridgePresentation';
export type {ActivityPhase} from './bridgePresentation';
