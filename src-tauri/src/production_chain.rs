//! The production chain as a built-in board on this computer. Starling opens the page the
//! owner's chain already serves and keeps no copy, so a fix made there shows here at once.
use crate::{production_monitor as monitor,published_boards::BoardInfo};
use crate::host_application::RouterCore;
pub(crate) const ID:&str="production-chain";
pub(crate) fn board(core:&RouterCore)->Option<BoardInfo>{
 let c=monitor::configured_chain(core)?;
 Some(BoardInfo{id:ID.into(),title:"生产链路".into(),revision:String::new(),available:std::path::Path::new(&c.chain_root).is_dir(),kind:Some("CHAIN".into()),replaces_legacy:false})
}
pub(crate) fn desktop_url(core:&RouterCore)->Result<String,String>{
 monitor::configured_chain(core).as_ref().and_then(monitor::chain_page).ok_or("PRODUCTION_CHAIN_UNAVAILABLE".into())
}
