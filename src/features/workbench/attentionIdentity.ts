export function failedAttentionKey(w:{threadId:string;generation:number;lastMessageAt?:number|null;changedAt?:number|null;snapshot:{state:string;turnId:string|null;itemId:string|null}}){
 const {state,turnId,itemId}=w.snapshot;
 const identity=['failure',w.threadId,w.generation,state,turnId,itemId];
 if(w.threadId.startsWith('claude_code:')&&state==='FAILED'&&turnId&&itemId)return JSON.stringify(identity);
 return JSON.stringify([...identity,w.lastMessageAt??null,w.changedAt??null]);
}
