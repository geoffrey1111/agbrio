import { invoke } from "@tauri-apps/api/core";
import { request } from "../../mobile/api";
import {readModels,chatCacheKey,historyCacheKey} from "./readModelCache";
import type { CodexWatch } from "./CodexNotifications";
import type { MobileCodexGoal, MobileCodexRequest } from "../../mobile/api";

export type ReplyOptions = { model?: string | null; effort?: string | null; attachments: string[]; mode?: string | null };
export type WatchReply = { nativeMessageId?:string|null; id: string; threadId: string; sourceSequence: number | null; expectedTurnId: string | null; mode: "SEND" | "QUEUE" | "STEER"; text: string; status: "QUEUED" | "SENDING" | "SENT" | "UNKNOWN" | "ACKNOWLEDGED" | "CANCELLED" | "FAILED"; turnId: string | null; errorCode: string | null; createdAt: number; options: ReplyOptions };
export type GoalTarget={threadId:string;generation:number;workstreamId:string|null;bindingRevision:number|null;role:"DECISION"|"EXECUTION"|null;endpointId:string|null};
export type GoalControls={target:GoalTarget;canPause:boolean;canResume:boolean;resumeRequiresOwnerAnswer:boolean;blockedReason:string|null};
export type GoalControlReceipt={id:string;threadId:string;payloadHash:string;status:"READY"|"SENDING"|"APPLIED"|"REJECTED"|"UNKNOWN";result:MobileCodexGoal|null;errorCode:string|null};
export type NativeTurnDiagnostic={threadId:string;turnId:string;status:string;errorCode:string|null;willRetry:boolean|null;confirmedTerminal:boolean};
export type ClaudeOwnerRequest={id:string;sessionId:string;kind:'QUESTION'|'PERMISSION';revision:number;status:string;payload:{questions?:{question:string;header?:string;options:{label:string;description?:string}[];multiSelect?:boolean}[];tool?:string;input?:unknown}};
export type WatchChatState = {queueStatus?:{reason:string;queuedCount:number;expiresAt?:number}|null;progress?:{publicPlan?:{content:string;status:"pending"|"in_progress"|"completed"}[];thoughtText?:string|null;recentTools?:{title:string;kind?:string|null;status:string;updatedAt:number}[];replyId?:string|null;processingObservedAt?:number|null;phase?:"ACCEPTED"|"THINKING"|"PUBLIC_MESSAGE"|"TOOL"|"PLAN"|null;lastNativeEventAt?:number|null;lastPublicTextAt?:number|null;activeTools:number;latestToolStatus?:string|null;promptPending:boolean;transportConnected:boolean};runtime?:import("./modelLabel").ConversationRuntime|null;provider?:"CODEX"|"CLAUDE_CODE"|"PI"|"ANTIGRAVITY";inputReady?:boolean;piTask?:{execution?:{loadedResources?:{instructions:{path:string;sha256:string}[]};runtimeLoaded:boolean;contextApplied:boolean;process:{administrator:boolean;pid:number};access:{roots:string[];writable:boolean;terminal:boolean;inheritContext:boolean};resources:{instructions:{path:string;sha256:string}[];skillRoots:string[]}};nativeBranch?:{revision:number;leafId:string|null};executionEpoch:string|null;taskId:string;loaded:boolean;canRestore:boolean;state:string;settings:{provider:string;model:string;thinking:string}|null;selectionSource:string;parent:{provider:string;externalId:string;cwd:string}};piChildren?:{watch:CodexWatch;relation:"AGBRIO_CROSS_PROVIDER_DELEGATION"}[];latestTurn?:NativeTurnDiagnostic|null;goalControls?:GoalControls|null; publicMessages?:ChatMessage[]; historyRevision?:string|null; taskTree?:ClaudeTaskTree; childResultsEnabled?:boolean;ownerRequests?:ClaudeOwnerRequest[];asyncQuestions?:(MobileCodexRequest&{answerId:string})[]; activity?:"THINKING"|"EXECUTING"|null; checkedAt?:number; watch: CodexWatch; host: string; ownedTurnId: string | null; controllableTurnId?:string|null; externalBusy: boolean; replies: WatchReply[]; requests: MobileCodexRequest[]; goal: MobileCodexGoal | null };
export type ChatCommand = { action: string; threadId: string; [key: string]: unknown };
export type NativeTurnCard={id:string;question?:string|null;actions:{label:string;message:string}[]};
export type ChatMessage = { clientId?:string|null; card?:NativeTurnCard|null; id: string; turnId: string; role: "user" | "assistant" | "tool"; toolName?:string|null;isError?:boolean|null; text: string; kind?:"PUBLIC"|"COLLABORATION"|"TOOL"; timestamp?:number; order?:number; revision?:number };
export type ChatHistory = { messages: ChatMessage[]; nextCursor: string | null; coverage?:string;ownerRequests?:ClaudeOwnerRequest[] };
export type ClaudeTaskTree={nodes:{sessionId:string;parentSessionId:string;title:string;depth:number;state:string;updatedAt:number}[];running:number;attention:number;unknown:number;limited:boolean};
export type ChatModel = { id: string; model: string; displayName: string; supportedReasoningEfforts: { reasoningEffort: string; description: string }[] };
export interface WatchChatApi { refreshState?(threadId:string):Promise<WatchChatState>;refreshHistory?(threadId:string):Promise<ChatHistory>;state(threadId: string): Promise<WatchChatState>; command<T>(input: ChatCommand): Promise<T>; cachedState?(threadId:string):WatchChatState|undefined; cachedHistory?(threadId:string):ChatHistory|undefined; subscribe?(threadId:string,listener:()=>void):()=>void }
const revision=(s:WatchChatState)=>JSON.stringify([s.watch.generation,s.watch.cwd,s.watch.snapshot.turnId,s.watch.snapshot.itemId,s.watch.snapshot.state,s.historyRevision]);
export function cachedWatchChatApi(raw:WatchChatApi):WatchChatApi {
 const state=async(threadId:string)=>{const next=await raw.state(threadId);if(next.watch.threadId!==threadId)throw Error("REPLY_TARGET_CHANGED_REFRESH");const old=readModels.peek<WatchChatState>(chatCacheKey(threadId));if(old&&revision(old)!==revision(next))readModels.invalidate(historyCacheKey(threadId));return next;};
 return {cachedState:id=>readModels.peek(chatCacheKey(id)),cachedHistory:id=>readModels.peek(historyCacheKey(id)),subscribe:(id,fn)=>{const a=readModels.subscribe(chatCacheKey(id),fn),b=readModels.subscribe(historyCacheKey(id),fn);return()=>{a();b();};},
 refreshState:id=>readModels.refresh(chatCacheKey(id),()=>state(id)),
 refreshHistory:id=>readModels.refresh(historyCacheKey(id),()=>raw.command<ChatHistory>({action:"HISTORY",threadId:id,cursor:null}),15000),
 state:id=>readModels.read(chatCacheKey(id),()=>state(id)),
 command:async<T>(input:ChatCommand)=>{
  if(input.action==="HISTORY"&&!input.cursor)return readModels.read<T>(historyCacheKey(input.threadId),()=>raw.command<T>(input),15000);
  const result=await raw.command<T>(input);
  if(input.action==="GOAL_CONTROL"){readModels.invalidate("bridge:");readModels.invalidate("bridge-activity:");}
  if(!["HISTORY","CHILD_HISTORY","OPTIONS","RECEIPT","GOAL_RECEIPT"].includes(input.action)){readModels.invalidate(chatCacheKey(input.threadId),true);readModels.invalidate(historyCacheKey(input.threadId));readModels.invalidate("notifications:");}
  return result;
 }};
}
export const desktopWatchChatApi = cachedWatchChatApi({state:threadId=>invoke(threadId.startsWith("claude_code:")?"claude_watch_chat":"codex_watch_chat",{threadId}),command:input=>invoke(input.threadId.startsWith("claude_code:")?"claude_watch_chat_command":"codex_watch_chat_command",{input})});
export const webWatchChatApi = cachedWatchChatApi({state:threadId=>request(`${threadId.startsWith("claude_code:")?"/claude-code/chat":"/codex-watches/chat"}/${encodeURIComponent(threadId)}`),command:input=>request(input.threadId.startsWith("claude_code:")?"/claude-code/chat":"/codex-watches/chat",{method:"POST",body:JSON.stringify(input)})});
