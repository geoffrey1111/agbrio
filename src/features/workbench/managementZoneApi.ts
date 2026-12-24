import {invoke,isTauri} from '@tauri-apps/api/core';
import {liveRequest} from '../../mobile/api';
export type ManagedConversation={threadId:string;localSessionId?:string;lastActivityAt?:number;label:string;provider:'CLAUDE_CODE'|'CODEX'|'PI'|'ANTIGRAVITY';cwd:string;generation:number;state:string;checkedAt:number;available:boolean;watchEnabled:boolean};
export type ManagementZone={failedNoticesCount?:number;managerStalled?:boolean;notificationDelivery?:{receiverOnline:boolean;checkedAt:number;pending:number;unconfirmed:number;oldestPendingAt:number|null;blocker?:string|null;expiresAt?:number|null;exhausted?:number;oldestPending?:{turnId:string;noticeId:string;offerCount:number;threadId?:string}|null}|null;reporting?:{mode:'OFF'|'IMPORTANT'|'ALL';targetZoneId:string|null;sourceId:string|null;receiverId:string|null;state:'OFF'|'ON'|'PAUSED'};id:string;name:string;managerId:string|null;manager:ManagedConversation|null;revision:number;updatedAt:number;members:{threadId:string;generation:number;conversation:ManagedConversation|null}[]};
export type ManagementSnapshot={zones:ManagementZone[];candidates:ManagedConversation[];legacyAssignments:{managerId:string;threadId:string}[]};
export type ManagementChange={requestId:string;action:'CREATE'|'ADOPT'|'APPOINT'|'ADD'|'MOVE'|'REMOVE'|'RENAME'|'DELETE'|'REPORTING';reportMode?:'OFF'|'IMPORTANT'|'ALL';reportTargetZoneId?:string;zoneId?:string;revision?:number;name?:string;managerId?:string;threadId?:string;generation?:number;fromRevision?:number;fromZoneId?:string;threadIds?:string[]};
export type ManagementApi={read:(refreshTitles?:boolean)=>Promise<ManagementSnapshot>;change:(input:ManagementChange)=>Promise<unknown>};
export const managementZoneApi:ManagementApi={
 read:(refreshTitles=false)=>isTauri()?invoke('management_zones_read',{refreshTitles}):liveRequest(refreshTitles?'/management-zones?refreshTitles=true':'/management-zones'),
 change:input=>isTauri()?invoke('management_zones_change',{input}):liveRequest('/management-zones',{method:'POST',body:JSON.stringify(input)}),
};
