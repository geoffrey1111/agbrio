/** Claude Desktop's documented link for a new Code session. It only prefills: the owner confirms the
 * folder and presses Enter, so nothing is ever sent from here.
 * https://support.claude.com/en/articles/14729294-open-claude-desktop-with-a-link */
export type ClaudeSessionLink={url:string;prefilled:boolean};
// Windows shells drop links beyond roughly 2 KB, and one Chinese character takes nine once encoded.
const LIMIT=2000;
export function claudeSessionLink(directory:string,text:string):ClaudeSessionLink{
 const folder=directory.trim(),base="claude://code/new",at=folder?`folder=${encodeURIComponent(folder)}`:"";
 const full=`${base}?q=${encodeURIComponent(text)}${at&&`&${at}`}`;
 return full.length<=LIMIT?{url:full,prefilled:true}:{url:at?`${base}?${at}`:base,prefilled:false};
}
export function openClaudeLink(url:string){const link=document.createElement("a");link.href=url;link.click();}
/** Opens the folder only, for text that is too long for a link. */
export const claudeFolderLink=(directory:string)=>`claude://code/new${directory.trim()?`?folder=${encodeURIComponent(directory.trim())}`:''}`;
