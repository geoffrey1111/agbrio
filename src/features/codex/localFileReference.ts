/** Recover only local drive references, never arbitrary web URLs or UNC shares. */
export function localFileReference(source:string){
 let raw=source.replace(/^(?:https?:\/\/tauri\.localhost\/|tauri:\/\/localhost\/)(?=\/?[a-z]:[\\/])/i,'').replace(/^file:\/\/\//i,'');
 return raw.replace(/^\/(?=[a-z]:[\\/])/i,'');
}
export function isLocalReference(source:string){return !/^(https?:|mailto:|#)/i.test(source)||localFileReference(source)!==source;}
export function localFileHref(source:string){
 const raw=localFileReference(source);
 if(/^[a-z]:[\\/]/i.test(raw))return `file:///${raw.replace(/\\/g,'/')}`;
 return /^[a-z][a-z0-9+.-]*:/i.test(source)?'#':source;
}
/** Clipboard paths are plain OS paths; never recursively decode literal percent names. */
export function copyFileReference(source:string,literal=false){
 let path=localFileReference(source);
 if(!isLocalReference(source))return source;
 if(!literal)path=path.replace(/(?:%[\da-f]{2})+/gi,part=>{try{return decodeURIComponent(part);}catch{return part;}});
 if(/^[a-z]:[\\/]/i.test(path))return (literal?path:path.replace(/(?:#L\d+|:\d+(?::\d+)?)$/,'')).replace(/\//g,'\\');
 return path;
}
export function copyFileDirectory(source:string,literal=false){
 if(!isLocalReference(source))return null;
 const path=copyFileReference(source,literal),separator=/^[a-z]:\\/i.test(path)?'\\':'/';
 const trimmed=path.replace(/[\\/]+$/,'');const index=trimmed.lastIndexOf(separator);
 if(index<0)return null;
 return index===2&&/^[a-z]:/i.test(trimmed)?trimmed.slice(0,3):trimmed.slice(0,index)||separator;
}
