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
export function copyFileReference(source:string){const path=localFileReference(source);try{return decodeURI(path);}catch{return path;}}
