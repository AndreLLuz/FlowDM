// User preferences are local to the FluxoDM-Chat sandbox, never Windows settings.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct UserSettings {
    connections:u8,
    show_complete:bool,
    dark:bool,
    remember_path:bool,
}
impl Default for UserSettings {
 fn default()->Self{Self{connections:8,show_complete:true,dark:true,remember_path:true}}
}
const SETTINGS_MAGIC:&[u8;8]=b"FLUXOP10";
const SETTINGS_MAX:usize=8192;
fn settings_path(dir:&Path)->PathBuf{dir.join("options-v1.dat")}
fn settings_check(s:&UserSettings)->std::io::Result<()>{
 if matches!(s.connections,1|2|4|8){Ok(())}
 else{Err(std::io::Error::new(std::io::ErrorKind::InvalidData,"Numero de conexoes invalido"))}
}
fn encode_settings(s:UserSettings)->std::io::Result<Vec<u8>>{
 settings_check(&s)?;
 let json=serde_json::to_vec(&serde_json::json!({
  "version":1,
  "connections":s.connections,
  "show_complete":s.show_complete,
  "dark":s.dark,
  "remember_path":s.remember_path
 })).map_err(std::io::Error::other)?;
 let digest=ring::digest::digest(&ring::digest::SHA256,&json);
 let mut result=Vec::with_capacity(44+json.len());
 result.extend_from_slice(SETTINGS_MAGIC);
 result.extend_from_slice(&(json.len() as u32).to_le_bytes());
 result.extend_from_slice(digest.as_ref());
 result.extend_from_slice(&json);
 Ok(result)
}
fn decode_settings(data:&[u8])->std::io::Result<UserSettings>{
 let invalid=||std::io::Error::new(std::io::ErrorKind::InvalidData,"Configuracoes invalidas ou alteradas");
 if data.len()<46||data.len()>SETTINGS_MAX||&data[..8]!=SETTINGS_MAGIC{return Err(invalid())}
 let n=u32::from_le_bytes(data[8..12].try_into().unwrap()) as usize;
 if n+44!=data.len(){return Err(invalid())}
 let body=&data[44..];
 if ring::digest::digest(&ring::digest::SHA256,body).as_ref()!=&data[12..44]{return Err(invalid())}
 let fields:serde_json::Value=serde_json::from_slice(body).map_err(|_|invalid())?;
 let map=fields.as_object().ok_or_else(invalid)?;
 if map.len()!=5||map.get("version").and_then(|v|v.as_u64())!=Some(1){return Err(invalid())}
 let boolean=|key:&str|map.get(key).and_then(|v|v.as_bool()).ok_or_else(invalid);
 let connections=map.get("connections").and_then(|v|v.as_u64()).and_then(|v|u8::try_from(v).ok()).ok_or_else(invalid)?;
 let s=UserSettings{connections,show_complete:boolean("show_complete")?,dark:boolean("dark")?,remember_path:boolean("remember_path")?};
 settings_check(&s)?;
 Ok(s)
}
fn read_user_settings(dir:&Path)->std::io::Result<Option<UserSettings>>{
 let path=settings_path(dir);
 let size=match std::fs::metadata(&path){
  Ok(m)=>m.len(),
  Err(e) if e.kind()==std::io::ErrorKind::NotFound=>return Ok(None),
  Err(e)=>return Err(e)
 };
 if size>SETTINGS_MAX as u64{return Err(std::io::Error::new(std::io::ErrorKind::InvalidData,"Configuracoes muito grandes"))}
 decode_settings(&std::fs::read(path)?).map(Some)
}
fn write_user_settings(dir:&Path,s:UserSettings)->std::io::Result<()>{
 let bytes=encode_settings(s)?;
 std::fs::create_dir_all(dir)?;
 let temporary=dir.join("options-v1.dat.new");
 {
  use std::io::Write;
  let mut file=std::fs::OpenOptions::new().write(true).create(true).truncate(true).open(&temporary)?;
  file.write_all(&bytes)?;
  file.sync_all()?;
 }
 #[link(name="kernel32")]extern "system" {
  fn MoveFileExW(from:*const u16,to:*const u16,flags:u32)->i32;
 }
 let to=settings_path(dir);
 let a=wide(&temporary.to_string_lossy());
 let b=wide(&to.to_string_lossy());
 if unsafe{MoveFileExW(a.as_ptr(),b.as_ptr(),0x1|0x8)}==0{return Err(std::io::Error::last_os_error())}
 Ok(())
}
unsafe fn active_user_settings()->UserSettings{
 UserSettings{connections:(*APP).default_connections,show_complete:(*APP).show_complete,
  dark:(*APP).dark,remember_path:(*APP).remember_path}
}
unsafe fn save_current_settings()->std::io::Result<()>{
 if (*APP).settings_blocked {
  return Err(std::io::Error::new(std::io::ErrorKind::InvalidData,"Configuracoes originais danificadas; arquivo preservado"))
 }
 write_user_settings(&(*APP).persistence_dir,active_user_settings())
}
unsafe fn restore_user_settings(){
 match read_user_settings(&(*APP).persistence_dir){
  Ok(None)=>{},
  Ok(Some(s))=>{
   (*APP).default_connections=s.connections;
   (*APP).show_complete=s.show_complete;
   (*APP).dark=s.dark;
   (*APP).remember_path=s.remember_path;
  },
  Err(e)=>{(*APP).settings_error=Some(e.to_string());(*APP).settings_blocked=true;}
 }
}
#[cfg(test)]
mod settings_tests {
 use super::*;
 #[test]fn defaults_roundtrip_and_bounds(){
  let defaults=UserSettings::default();
  assert_eq!(decode_settings(&encode_settings(defaults).unwrap()).unwrap(),defaults);
  for n in [1,2,4,8] {
   let set=UserSettings{connections:n,show_complete:false,dark:false,remember_path:false};
   assert_eq!(decode_settings(&encode_settings(set).unwrap()).unwrap(),set)
  }
  for n in [0,3,5,9,20] {assert!(encode_settings(UserSettings{connections:n,..defaults}).is_err())}
 }
 #[test]fn checksum_and_fields_fail_closed(){
  let mut bytes=encode_settings(UserSettings::default()).unwrap();
  *bytes.last_mut().unwrap()^=1;
  assert!(decode_settings(&bytes).is_err());
  let bytes=encode_settings(UserSettings::default()).unwrap();
  assert!(decode_settings(&bytes[..bytes.len()-1]).is_err());
  assert!(decode_settings(&[0u8;10]).is_err());
 }
 #[test]fn file_roundtrip(){
  let dir=std::env::temp_dir().join(format!("fluxodm-options-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
  assert_eq!(read_user_settings(&dir).unwrap(),None);
  let a=UserSettings{connections:2,..UserSettings::default()};
  write_user_settings(&dir,a).unwrap();
  assert_eq!(read_user_settings(&dir).unwrap(),Some(a));
  let b=UserSettings{connections:4,show_complete:false,..a};
  write_user_settings(&dir,b).unwrap();
  assert_eq!(read_user_settings(&dir).unwrap(),Some(b));
  std::fs::remove_dir_all(dir).unwrap();
 }
}
