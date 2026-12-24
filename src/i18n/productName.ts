/** The product is shown as Starling. Catalog keys keep the earlier name, and tool names (agbrio_*),
 * the MCP server name, file paths and executables are technical identifiers that must not change. */
export const PRODUCT_NAME="Starling";
export function productText(text:string){return text.replace(/(?<![\w/\\.-])Agbrio(?![\w/\\]|\.\w)/g,PRODUCT_NAME);}
