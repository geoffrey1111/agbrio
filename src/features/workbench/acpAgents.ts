/** Apps Starling drives over the Agent Client Protocol. The same table is `crates/router-core/src/acp.rs`. */
export type AcpAgent={id:string;prefix:string;label:string};
export const ACP_AGENTS:AcpAgent[]=[
 {id:'ANTIGRAVITY',prefix:'antigravity:',label:'Antigravity'},
 {id:'OPENCODE',prefix:'opencode:',label:'OpenCode'},
 {id:'GEMINI',prefix:'gemini:',label:'Gemini CLI'},
 {id:'COPILOT',prefix:'copilot:',label:'GitHub Copilot CLI'},
 {id:'QWEN',prefix:'qwen:',label:'Qwen Code'},
 {id:'KIMI',prefix:'kimi:',label:'Kimi Code'},
 {id:'CODEBUDDY',prefix:'codebuddy:',label:'CodeBuddy'},
 {id:'GROK',prefix:'grok:',label:'Grok Build'},
 {id:'CURSOR',prefix:'cursor:',label:'Cursor CLI'},
 {id:'GOOSE',prefix:'goose:',label:'goose'},
 {id:'KIRO',prefix:'kiro:',label:'Kiro CLI'},
 {id:'HERMES',prefix:'hermes:',label:'Hermes Agent'},
];
export const acpAgent=(threadId:string)=>ACP_AGENTS.find(agent=>threadId.startsWith(agent.prefix));
export const isAcpProvider=(provider?:string)=>ACP_AGENTS.some(agent=>agent.id===provider);
/** Managers Starling can wake by itself. */
export const canBeWoken=(provider?:string)=>provider==='CODEX'||isAcpProvider(provider);
