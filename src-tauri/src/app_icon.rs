//! The icon file holds one drawing per size; small ones are drawn bolder. Scaling any
//! other size down or up looks blurred, so each place gets the drawing made for it.
const FILE:&[u8]=include_bytes!("../icons/icon.ico");
/// PNG bytes of the smallest drawing that covers `pixels`, or the largest one.
fn drawing(pixels:u32)->&'static [u8]{
 let word=|at:usize|u16::from_le_bytes([FILE[at],FILE[at+1]]) as usize;let long=|at:usize|u32::from_le_bytes([FILE[at],FILE[at+1],FILE[at+2],FILE[at+3]]) as usize;
 let mut all:Vec<(u32,&[u8])>=(0..word(4)).map(|i|{let at=6+i*16;let width=if FILE[at]==0{256}else{FILE[at] as u32};(width,&FILE[long(at+12)..long(at+12)+long(at+8)])}).collect();
 all.sort_by_key(|(w,_)|*w);all.iter().find(|(w,_)|*w>=pixels).or(all.last()).expect("icon file has drawings").1
}
fn scaled(base:f64,scale:f64)->u32{(base*scale).round() as u32}
pub(crate) fn tray(scale:f64)->Result<tauri::image::Image<'static>,Box<dyn std::error::Error>>{
 let picture=image::load_from_memory_with_format(drawing(scaled(16.,scale)),image::ImageFormat::Png)?.to_rgba8();let(w,h)=picture.dimensions();
 Ok(tauri::image::Image::new_owned(picture.into_raw(),w,h))
}
/// Title bar and taskbar icons, for the scale of the screen the window is on.
#[cfg(windows)]
pub(crate) fn apply<R:tauri::Runtime>(window:&tauri::Window<R>,scale:f64){
 use windows::Win32::{Foundation::{HWND,LPARAM,WPARAM},UI::WindowsAndMessaging::{CreateIconFromResourceEx,DestroyIcon,SendMessageW,HICON,ICON_BIG,ICON_SMALL,LR_DEFAULTCOLOR,WM_SETICON}};
 use std::sync::Mutex;static HELD:Mutex<[isize;2]>=Mutex::new([0;2]);
 let Ok(raw)=window.hwnd()else{return;};let hwnd=HWND(raw.0);let mut held=HELD.lock().unwrap_or_else(|e|e.into_inner());
 for(slot,kind,base)in[(0,ICON_SMALL,16.),(1,ICON_BIG,32.)]{let size=scaled(base,scale);
  // SAFETY: `drawing` is a complete PNG icon image; the previous handle is one this function created.
  unsafe{let Ok(icon)=CreateIconFromResourceEx(drawing(size),true,0x0003_0000,size as i32,size as i32,LR_DEFAULTCOLOR)else{continue;};
   SendMessageW(hwnd,WM_SETICON,Some(WPARAM(kind as usize)),Some(LPARAM(icon.0 as isize)));
   let old=std::mem::replace(&mut held[slot],icon.0 as isize);if old!=0{let _=DestroyIcon(HICON(old as *mut _));}}
 }
}
/// Right after an update Windows can keep an empty picture for this window's taskbar button,
/// because the button appears while the shell is still rereading the replaced program.
/// Adding the button again once that has settled makes it read the picture anew.
#[cfg(windows)]
pub(crate) fn settle_taskbar(window:tauri::WebviewWindow){
 std::thread::spawn(move||{std::thread::sleep(std::time::Duration::from_secs(4));let target=window.clone();let _=window.run_on_main_thread(move||{
  use windows::Win32::{Foundation::HWND,System::Com::{CoCreateInstance,CLSCTX_INPROC_SERVER},UI::{Shell::{ITaskbarList,TaskbarList},WindowsAndMessaging::IsWindowVisible}};
  let Ok(raw)=target.hwnd()else{return;};let hwnd=HWND(raw.0);
  // SAFETY: the window belongs to this process and the call runs on its own thread. A hidden window has no button to renew.
  unsafe{if !IsWindowVisible(hwnd).as_bool(){return;}let Ok(list)=CoCreateInstance::<_,ITaskbarList>(&TaskbarList,None,CLSCTX_INPROC_SERVER)else{return;};
   if list.HrInit().is_ok()&&list.DeleteTab(hwnd).is_ok(){let _=list.AddTab(hwnd);}}
 });});
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn each_screen_scale_gets_a_drawing_of_exactly_its_size(){
  for scale in [1.,1.25,1.5,2.]{let i=tray(scale).unwrap();assert_eq!((i.width(),i.height()),(scaled(16.,scale),scaled(16.,scale)),"tray at {scale}");
   let big=scaled(32.,scale);let p=image::load_from_memory(drawing(big)).unwrap();assert_eq!(p.width(),big,"taskbar at {scale}");}
  assert_eq!(image::load_from_memory(drawing(900)).unwrap().width(),256);
 }
}
