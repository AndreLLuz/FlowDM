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
 fn SHOpenWithDialog(parent:Hwnd,info:*const OpenAsInfo)->i32;
}
#[repr(C)]
struct OpenAsInfo { file:*const u16, class:*const u16, flags:u32 }
const ERROR_CANCELLED_HRESULT:u32=0x8007_04C7;
fn open_with_succeeded(result:i32)->bool { result>=0 || result as u32==ERROR_CANCELLED_HRESULT }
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
fn existing_torrent_folder(download:&Download)->Option<PathBuf>{
 if !download.real || !crate::torrent::is_torrent_source(&download.url) {return None}
 let path=PathBuf::from(&download.destination);
 if !path.is_absolute() || !path.is_dir() {return None}
 let metadata=std::fs::symlink_metadata(&path).ok()?;
 if metadata.file_type().is_symlink() {return None}
 Some(path)
}
fn open_folder_available(download:&Download)->bool {
 existing_torrent_folder(download).is_some() || completed_local_file(download).is_some()
}
fn supports_open_with(path:&Path)->bool {
 !path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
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
 if matches!(action,412|142) {
  if let Some(folder)=existing_torrent_folder(download) {
   let folder=shell_wide(folder.as_os_str());
   let result=ShellExecuteW(owner,wide("open").as_ptr(),folder.as_ptr(),
    std::ptr::null(),std::ptr::null(),1);
   return (result as usize)>32
  }
 }
 let Some(path)=completed_local_file(download) else{return false};
 let filename=shell_wide(path.as_os_str());
 match action{
  410|140=>{
   let result=ShellExecuteW(owner,wide("open").as_ptr(),filename.as_ptr(),
    std::ptr::null(),std::ptr::null(),1);
   (result as usize)>32
  },
  411|141=>{
   if !supports_open_with(&path) {return false;}
   // Windows app chooser for formats such as MP3 and ZIP; executables use Open.
   // "openas" via ShellExecute fails with SE_ERR_NOASSOC on Windows 11; the
   // documented SHOpenWithDialog API (Windows 8+) opens the same chooser.
   let info=OpenAsInfo{file:filename.as_ptr(),class:std::ptr::null(),
    flags:0x1|0x4}; // OAIF_ALLOW_REGISTRATION | OAIF_EXEC
   open_with_succeeded(SHOpenWithDialog(owner,&info))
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
   wide("FlowDM").as_ptr(),0x30);
 }
}

#[cfg(test)]
mod file_actions_tests {
 use super::*;
 #[test]
 fn open_with_is_available_for_media_and_archives_but_not_executables() {
  assert!(supports_open_with(Path::new("song.mp3")));
  assert!(supports_open_with(Path::new("archive.zip")));
  assert!(!supports_open_with(Path::new("setup.exe")));
 }
 #[test]
 fn open_with_treats_user_cancel_as_non_error() {
  assert!(open_with_succeeded(0));
  assert!(open_with_succeeded(0x8007_04C7u32 as i32));
  assert!(!open_with_succeeded(0x8007_0002u32 as i32));
 }
 #[test]
 fn torrent_open_folder_is_available_only_when_its_destination_exists() {
  let sandbox=std::env::temp_dir().join(format!("flowdm-torrent-folder-action-{}-{}",
    std::process::id(),
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
  let folder=sandbox.join("Sintel");
  std::fs::create_dir_all(&folder).unwrap();
  let mut d=Download::demo();
  d.real=true;
  d.url="magnet:?xt=urn:btih:0000000000000000000000000000000000000000".into();
  d.destination=folder.to_string_lossy().into_owned();
  d.status=Status::Running;
  assert!(open_folder_available(&d), "torrent folder can be opened before completion");
  d.destination=sandbox.join("missing").to_string_lossy().into_owned();
  assert!(!open_folder_available(&d), "missing torrent folder remains unavailable");
  std::fs::remove_dir_all(sandbox).unwrap();
 }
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
