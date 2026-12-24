import {useSyncExternalStore} from "react";
import en from "./en.json";
import traditional from "./zh-TW.json";
import singular from "./en-singular.json";

import {productText} from "./productName";
import {getLanguage,getLanguagePreference,subscribe,type Language} from "./locale";
export {getLanguage,getLanguagePreference,resolveLanguage,setLanguagePreference} from "./locale";
export type {Language,LanguagePreference} from "./locale";
const dictionaries:Record<Exclude<Language,"zh-CN">,Record<string,string>>={en,"zh-TW":traditional};
export function useLanguage(){return useSyncExternalStore(subscribe,getLanguage,getLanguage);}
export function useLanguagePreference(){useLanguage();return useSyncExternalStore(subscribe,getLanguagePreference,getLanguagePreference);}
// Translate only explicitly marked application copy. Conversation content,
// names, file bytes, identifiers and outgoing instructions never pass here.
const sourceByTranslation=new Map<string,string>();
for(const dictionary of Object.values(dictionaries))for(const[source,value]of Object.entries(dictionary))for(const shown of [value,productText(value),productText(source)])if(shown!==source&&!sourceByTranslation.has(shown))sourceByTranslation.set(shown,source);
/** Text handed to an AI keeps the MCP server's real name instead of the display name. */
export function agentText(source:string):string {const language=getLanguage();return language==="zh-CN"?source:dictionaries[language][source]??source;}
export function t(source:string|null|undefined,...values:unknown[]):string {
 if(source==null)return "";
 const key=sourceByTranslation.get(source)??source;
 const language=getLanguage();const format=productText(language==="zh-CN"?key:dictionaries[language][key]??key);
 return format.replace(/\{(\d+)\}/g,(match,index)=>Number(index)<values.length?String(values[Number(index)]??""):match);
}
/** Quantity grammar is explicit; numbers in native IDs are never plural counts. */
export function tc(source:string,count:number,...values:unknown[]):string {
 const slots=values.length?values:[count];
 const format=getLanguage()==="en"&&new Intl.PluralRules("en").select(count)==="one"?(singular as Record<string,string>)[source]:undefined;
 return format?productText(format).replace(/\{(\d+)\}/g,(match,index)=>Number(index)<slots.length?String(slots[Number(index)]??""):match):t(source,...slots);
}
