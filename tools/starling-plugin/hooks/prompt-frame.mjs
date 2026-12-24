/** Claude Code stores a plugin-submitted prompt inside its own framing:
 * "The <name> plugin sent a message:\n<text>\n\nThis is how Claude Code surfaces ...".
 * The name shown is Claude's choice; callers prove the sender by the row's origin.
 * Returns the exact submitted text, or the input unchanged. */
const PREFIX=/^The [^\n]{1,64} plugin sent a message:\n/;
const SUFFIX='\n\nThis is how Claude Code surfaces a prompt a plugin submits';
export function unwrapPluginPrompt(text){
  const framed=typeof text==='string'?PREFIX.exec(text):null;if(!framed)return text;
  const body=text.slice(framed[0].length),end=body.lastIndexOf(SUFFIX);
  return end<0?body:body.slice(0,end);
}
