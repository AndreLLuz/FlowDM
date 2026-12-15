// Actions for completed downloads. No command shell or URL execution.
use std::{ffi::OsStr, os::windows::ffi::OsStrExt};
#[link(name="shell32")]
extern "system" {
 fn ShellExecuteW(hwnd: Hwnd, operation:*const u16, file:*const u16,
  params:*const u16, directory:*const u16, show:i32)->Handle;
 fn ILFindLastID(pidl:Handle)->Handle;
 fn SHParseDisplayName(name:*const u16, binding:Handle, pidl:*mut Handle,
  attrs:u32, result:*mut u32)->i32;
 fn SHOpenFolderAndSelectItems(folder:Handle,count:u32,children:*const Handle,flags:u32)->i32;
}
#[link(name="ole32")]
extern "system" {
    fn CoTaskMemFree(ptr:Handle);
    fn CoInitializeEx(reserved:Handle,flags:u32)->i32;
    fn CoUninitialize();
}
fn shell_wide(value:&OsStr)->Vec<u16>{value.encode_wide().chain(Some(0)).collect()}
fn completed_local_file(download:&Download)->Option<PathBuf>{
 if !download.real || download.status != Status::Complete ||
  crate::torrent::is_torrent_source(&download.url) {return None}
 let path=PathBuf::from(&download.destination);
 if !path.is_absolute() || !path.is_file() {return None}
 Some(path)
}
fn safe_explorer_select(path:&Path)->bool {
 // SHParseDisplayName accepts a filesystem path; no shell command is interpreted.
 let Some(parent)=path.parent() else{return false};
 let parent=shell_wide(parent.as_os_str());
 let file=shell_wide(path.as_os_str());
 let mut pidl:Handle=std::ptr::null_mut();
 let mut child:Handle=std::ptr::null_mut();
 unsafe {
  let com_status=CoInitializeEx(std::ptr::null_mut(),2);
  let folder_ok=SHParseDisplayName(parent.as_ptr(),std::ptr::null_mut(),&mut pidl,0,std::ptr::null_mut())>=0;
  let child_ok=SHParseDisplayName(file.as_ptr(),std::ptr::null_mut(),&mut child,0,std::ptr::null_mut())>=0;
  let relative=if child_ok {ILFindLastID(child)} else {std::ptr::null_mut()};
  let success=folder_ok&&!relative.is_null()&&SHOpenFolderAndSelectItems(pidl,1,&relative,0)>=0;
  if !pidl.is_null(){CoTaskMemFree(pidl)}
  if !child.is_null(){CoTaskMemFree(child)}
  if com_status>=0 {CoUninitialize();}
  success
 }
}
unsafe fn file_action(download:&Download,action:i32,owner:Hwnd)->bool{
 let Some(path)=completed_local_file(download) else{return false};
 let filename=shell_wide(path.as_os_str());
 match action{
  410|140=>{
   let result=ShellExecuteW(owner,wide("open").as_ptr(),filename.as_ptr(),
    std::ptr::null(),std::ptr::null(),1);
   (result as usize)>32
  },
  411|141=>{
   // The Windows 'openas' verb shows an app chooser for this exact local file.
   let result=ShellExecuteW(owner,wide("openas").as_ptr(),filename.as_ptr(),
    std::ptr::null(),std::ptr::null(),1);
   (result as usize)>32
  },
  412|142=>safe_explorer_select(&path),
  _=>false
 }
}
unsafe fn selected_file_action(action:i32,owner:Hwnd){
 let d=if owner==(*APP).complete {
  (*APP).complete_download_id.and_then(|id|(*APP).downloads.iter().find(|d|d.id==id).cloned())
 }else{
  selected()
 };
 let Some(download)=d else{return};
 if !file_action(&download,action,owner){
  MessageBoxW(owner,wide(ui_text("Nao foi possivel abrir este arquivo ou pasta. Confira se o destino ainda existe.")).as_ptr(),
   wide("FluxoDM").as_ptr(),0x30);
 }
}

#[cfg(test)]
mod file_actions_tests {
 use super::*;
 #[test]
 fn completed_file_availability_is_strict() {
  let sandbox=std::env::temp_dir().join(format!("fluxodm-actions-{}-{}",std::process::id(),
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
  std::fs::create_dir_all(&sandbox).unwrap();
  let file=sandbox.join("harmless-test.txt");
  std::fs::write(&file,b"sample content").unwrap();
  let mut d=Download::demo();
  d.status=Status::Complete;
  d.destination=file.to_string_lossy().into_owned();
  assert!(completed_local_file(&d).is_none(),"Demo cannot open");
  d.real=true;
  assert_eq!(completed_local_file(&d),Some(file.clone()));
  d.status=Status::Paused;
  assert!(completed_local_file(&d).is_none(),"Incomplete cannot open");
  d.status=Status::Complete;
  d.destination=sandbox.join("not-downloaded.txt").to_string_lossy().into_owned();
  assert!(completed_local_file(&d).is_none(),"Missing file cannot open");
  d.destination="some-relative-file.txt".into();
  assert!(completed_local_file(&d).is_none(),"Relative file cannot open");
  std::fs::remove_dir_all(sandbox).unwrap();
 }
}
