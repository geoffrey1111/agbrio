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
 {id:'DROID',prefix:'droid:',label:'Factory Droid'},
 {id:'CLINE',prefix:'cline:',label:'Cline'},
 {id:'KILO',prefix:'kilo:',label:'Kilo Code'},
 {id:'JUNIE',prefix:'junie:',label:'Junie'},
 {id:'DEVIN',prefix:'devin:',label:'Devin CLI'},
 {id:'MUSE',prefix:'muse:',label:'Muse Code'},
 {id:'VIBE',prefix:'vibe:',label:'Mistral Vibe'},
 {id:'AUGGIE',prefix:'auggie:',label:'Auggie CLI'},
 {id:'QODER',prefix:'qoder:',label:'Qoder CLI'},
 {id:'MINIMAX',prefix:'minimax:',label:'MiniMax Code'},
 {id:'OPENCLAW',prefix:'openclaw:',label:'OpenClaw'},
 {id:'DUO',prefix:'duo:',label:'GitLab Duo CLI'},
 {id:'BOB',prefix:'bob:',label:'IBM Bob'},
 {id:'POOLSIDE',prefix:'poolside:',label:'Poolside'},
 {id:'COMMANDCODE',prefix:'commandcode:',label:'Command Code'},
 {id:'STAKPAK',prefix:'stakpak:',label:'Stakpak'},
 {id:'AUTOHAND',prefix:'autohand:',label:'Autohand Code'},
 {id:'DIMCODE',prefix:'dimcode:',label:'DimCode'},
 {id:'DIRAC',prefix:'dirac:',label:'Dirac'},
 {id:'KIMCHI',prefix:'kimchi:',label:'Kimchi'},
];
/** An app the owner added on the computer. Its name is part of the id, so the phone can show it too. */
export const addedLabel=(id:string)=>/^ADDED_([A-Za-z0-9_]{1,32})$/.exec(id)?.[1].replace(/_/g,' ');
const added=(threadId:string):AcpAgent|undefined=>{const name=/^added_([A-Za-z0-9_]{1,32}):/.exec(threadId)?.[1];return name?{id:`ADDED_${name}`,prefix:`added_${name}:`,label:name.replace(/_/g,' ')}:undefined;};
export const acpAgent=(threadId:string)=>ACP_AGENTS.find(agent=>threadId.startsWith(agent.prefix))??added(threadId);
export const isAcpProvider=(provider?:string)=>Boolean(provider)&&(ACP_AGENTS.some(agent=>agent.id===provider)||Boolean(addedLabel(provider!)));
/** Managers Starling can wake by itself. */
export const canBeWoken=(provider?:string)=>provider==='CODEX'||isAcpProvider(provider);
