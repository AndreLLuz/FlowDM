// User preferences are local to the FluxoDM-Chat sandbox, never Windows settings.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct UserSettings {
    connections:u8,
    show_complete:bool,
    dark:bool,
    remember_path:bool,
    language:u8,
    speed_limiter_enabled:bool,
    speed_limiter_always_start:bool,
    speed_limit_kib:u64,
    remember_limit:bool,
    remembered_limit:Option<u64>,
    use_server_creation_date:bool,
}
impl Default for UserSettings {
 fn default()->Self{Self{connections:8,show_complete:true,dark:true,remember_path:true,language:28,speed_limiter_enabled:false,speed_limiter_always_start:false,speed_limit_kib:512,remember_limit:false,remembered_limit:None,use_server_creation_date:false}}
}
impl UserSettings {
    fn new_task_limit(&self) -> Option<u64> {
        if self.remember_limit { self.remembered_limit } else { None }
    }
}
const SETTINGS_MAGIC:&[u8;8]=b"FLUXOP10";
const SETTINGS_MAX:usize=8192;
#[repr(C)]
struct ProxyBlob { len: u32, data: *mut u8 }
fn protect_proxy_data(bytes: &[u8], encrypt: bool) -> std::io::Result<Vec<u8>> {
    #[link(name="crypt32")]
    extern "system" {
        fn CryptProtectData(input:*mut ProxyBlob, description:*const u16, entropy:*mut ProxyBlob, reserved:*mut std::ffi::c_void, prompt:*mut std::ffi::c_void, flags:u32, output:*mut ProxyBlob)->i32;
        fn CryptUnprotectData(input:*mut ProxyBlob, description:*mut *mut u16, entropy:*mut ProxyBlob, reserved:*mut std::ffi::c_void, prompt:*mut std::ffi::c_void, flags:u32, output:*mut ProxyBlob)->i32;
    }
    #[link(name="kernel32")]
    extern "system" { fn LocalFree(memory:*mut std::ffi::c_void)->*mut std::ffi::c_void; }
    let mut input = ProxyBlob { len: bytes.len() as u32, data: bytes.as_ptr() as *mut u8 };
    let mut output = ProxyBlob { len: 0, data: std::ptr::null_mut() };
    let ok = unsafe {
        if encrypt { CryptProtectData(&mut input, std::ptr::null(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), 1, &mut output) }
        else { CryptUnprotectData(&mut input, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), 1, &mut output) }
    };
    if ok == 0 { return Err(std::io::Error::last_os_error()); }
    let data = unsafe { std::slice::from_raw_parts(output.data, output.len as usize).to_vec() };
    unsafe { LocalFree(output.data.cast()); }
    Ok(data)
}
fn read_download_proxy(dir: &Path) -> std::io::Result<crate::transport::DownloadProxy> {
    match std::fs::read(dir.join("download-proxy.dat")) {
        Ok(data) => {
            let decoded = protect_proxy_data(&data, false)?;
            let proxy: crate::transport::DownloadProxy = serde_json::from_slice(&decoded).map_err(|_| std::io::Error::other("Configuração de proxy inválida."))?;
            proxy.validate()?;
            Ok(proxy)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(crate::transport::DownloadProxy { http: true, https: true, ..Default::default() }),
        Err(e) => Err(e),
    }
}
fn save_download_proxy(dir: &Path, proxy: &crate::transport::DownloadProxy) -> std::io::Result<()> {
    proxy.validate()?;
    let data = serde_json::to_vec(proxy).map_err(|_| std::io::Error::other("Configuração de proxy inválida."))?;
    let encrypted = protect_proxy_data(&data, true)?;
    std::fs::create_dir_all(dir)?;
    let tmp = dir.join("download-proxy.dat.new");
    std::fs::write(&tmp, encrypted)?;
    #[link(name="kernel32")] extern "system" { fn MoveFileExW(from:*const u16,to:*const u16,flags:u32)->i32; }
    let from = wide(&tmp.to_string_lossy());
    let to = wide(&dir.join("download-proxy.dat").to_string_lossy());
    if unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), 0x1|0x8) } == 0 { return Err(std::io::Error::last_os_error()); }
    Ok(())
}
type SiteCredentials = Vec<(String, String, String)>;

fn validate_site_credentials(values: &[(String, String, String)]) -> std::io::Result<()> {
    let mut prefixes = std::collections::HashSet::new();
    for (site, user, password) in values {
        let valid = crate::transport::site_credential_prefix(site)
            .is_some_and(|prefix| prefixes.insert(prefix.to_string()));
        if !valid || user.is_empty() || user.len() > 1024 || user.contains(':')
            || user.chars().any(char::is_control) || password.is_empty()
            || password.len() > 4096 || password.chars().any(char::is_control) {
            return Err(std::io::Error::other("Prefixo repetido ou credencial inválida."));
        }
    }
    Ok(())
}

fn read_site_credentials(dir: &Path) -> std::io::Result<SiteCredentials> {
    let data = match std::fs::read(dir.join("site-credentials.dat")) {
        Ok(data) => data,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let decoded = protect_proxy_data(&data, false)?;
    let values: SiteCredentials = serde_json::from_slice(&decoded)
        .map_err(|_| std::io::Error::other("Cadastro de credenciais inválido."))?;
    validate_site_credentials(&values)?;
    Ok(values)
}

fn save_site_credentials(dir: &Path, values: &[(String, String, String)]) -> std::io::Result<()> {
    read_site_credentials(dir)?;
    validate_site_credentials(values)?;
    let data = serde_json::to_vec(values).map_err(|_| std::io::Error::other("Cadastro de credenciais inválido."))?;
    let encrypted = protect_proxy_data(&data, true)?;
    std::fs::create_dir_all(dir)?;
    let tmp = dir.join("site-credentials.dat.new");
    std::fs::write(&tmp, encrypted)?;
    #[link(name="kernel32")] extern "system" { fn MoveFileExW(from:*const u16,to:*const u16,flags:u32)->i32; }
    let from = wide(&tmp.to_string_lossy());
    let to = wide(&dir.join("site-credentials.dat").to_string_lossy());
    if unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), 0x1|0x8) } == 0 { return Err(std::io::Error::last_os_error()); }
    Ok(())
}
fn settings_path(dir:&Path)->PathBuf{dir.join("options-v1.dat")}
fn temporary_folder_path(dir:&Path)->PathBuf{
 std::fs::read_to_string(dir.join("temporary-folder.txt")).ok().map(|value|PathBuf::from(value.trim()))
  .filter(|path|path.is_absolute()).unwrap_or_else(||dir.join("Temp"))
}
fn save_temporary_folder(dir:&Path,path:&Path)->std::io::Result<()> {
 if !path.is_absolute() {
  return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput,"A pasta temporária precisa ser um caminho absoluto."));
 }
 std::fs::create_dir_all(path)?;
 std::fs::create_dir_all(dir)?;
 let temporary=dir.join("temporary-folder.txt.new");
 std::fs::write(&temporary,path.to_string_lossy().as_bytes())?;
 #[link(name="kernel32")]extern "system"{fn MoveFileExW(from:*const u16,to:*const u16,flags:u32)->i32;}
 let from=wide(&temporary.to_string_lossy()); let to=wide(&dir.join("temporary-folder.txt").to_string_lossy());
 if unsafe{MoveFileExW(from.as_ptr(),to.as_ptr(),0x1|0x8)}==0{return Err(std::io::Error::last_os_error())}
 Ok(())
}

#[derive(Clone,Debug,PartialEq,Eq,serde::Serialize,serde::Deserialize)]
pub(crate) struct DownloadPreferences {
 pub(crate) progress_start:u8,
 pub(crate) progress_show_speed:bool,
 pub(crate) progress_show_completion:bool,
 pub(crate) progress_show_hide_buttons:bool,
 pub(crate) start_show_confirmation:bool,
 pub(crate) start_queue_only:bool,
 pub(crate) ignore_partial_mtime:bool,
 pub(crate) antivirus_executable:String,
 pub(crate) antivirus_arguments:String,
}
impl Default for DownloadPreferences {
 fn default()->Self{Self{progress_start:0,progress_show_speed:true,progress_show_completion:true,progress_show_hide_buttons:true,start_show_confirmation:true,start_queue_only:false,ignore_partial_mtime:false,antivirus_executable:String::new(),antivirus_arguments:String::new()}}
}
const DOWNLOAD_PREFS_MAGIC:&[u8;8]=b"FLUXDL01";
fn download_preferences_path(dir:&Path)->PathBuf{dir.join("download-preferences.dat")}
fn decode_download_preferences(data:&[u8])->std::io::Result<DownloadPreferences>{
 let invalid=||std::io::Error::new(std::io::ErrorKind::InvalidData,"Preferências de download inválidas");
 if data.len()<44||data.len()>32_768||&data[..8]!=DOWNLOAD_PREFS_MAGIC{return Err(invalid())}
 let length=u32::from_le_bytes(data[8..12].try_into().unwrap()) as usize;
 if length+44!=data.len(){return Err(invalid())}
 let body=&data[44..];
 if ring::digest::digest(&ring::digest::SHA256,body).as_ref()!=&data[12..44]{return Err(invalid())}
 let prefs:DownloadPreferences=serde_json::from_slice(body).map_err(|_|invalid())?;
 if prefs.progress_start>3||prefs.antivirus_executable.len()>32768||prefs.antivirus_arguments.len()>8192{return Err(invalid())}
 Ok(prefs)
}
pub(crate) fn read_download_preferences(dir:&Path)->std::io::Result<DownloadPreferences>{
 match std::fs::read(download_preferences_path(dir)){Ok(data)=>decode_download_preferences(&data),Err(error) if error.kind()==std::io::ErrorKind::NotFound=>Ok(DownloadPreferences::default()),Err(error)=>Err(error)}
}
fn encode_download_preferences(prefs:&DownloadPreferences)->std::io::Result<Vec<u8>>{
 if prefs.progress_start>3||prefs.antivirus_executable.len()>32768||prefs.antivirus_arguments.len()>8192{return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput,"Preferências de download excedem os limites."))}
 let body=serde_json::to_vec(prefs).map_err(std::io::Error::other)?;
 let mut result=Vec::with_capacity(body.len()+44);result.extend_from_slice(DOWNLOAD_PREFS_MAGIC);result.extend_from_slice(&(body.len() as u32).to_le_bytes());result.extend_from_slice(ring::digest::digest(&ring::digest::SHA256,&body).as_ref());result.extend_from_slice(&body);Ok(result)
}
pub(crate) fn write_download_preferences(dir:&Path,prefs:&DownloadPreferences)->std::io::Result<()>{
 let data=encode_download_preferences(prefs)?;std::fs::create_dir_all(dir)?;let tmp=dir.join("download-preferences.dat.new");std::fs::write(&tmp,data)?;
 #[link(name="kernel32")]extern "system"{fn MoveFileExW(from:*const u16,to:*const u16,flags:u32)->i32;}
 let from=wide(&tmp.to_string_lossy());let to=wide(&download_preferences_path(dir).to_string_lossy());
 if unsafe{MoveFileExW(from.as_ptr(),to.as_ptr(),0x1|0x8)}==0{return Err(std::io::Error::last_os_error())}Ok(())
}
fn settings_check(s:&UserSettings)->std::io::Result<()>{
 if crate::transport::HTTP_CONNECTION_CHOICES.contains(&s.connections) && (s.language as usize) < LANGUAGES.len()
    && (1..=102_400).contains(&s.speed_limit_kib)
    && s.remembered_limit.is_none_or(|v| (1024..=10_000_000*1024).contains(&v)){Ok(())}
 else{Err(std::io::Error::new(std::io::ErrorKind::InvalidData,"Preferencia de conexoes ou idioma invalida"))}
}
fn encode_settings(s:UserSettings)->std::io::Result<Vec<u8>>{
 settings_check(&s)?;
 let json=serde_json::to_vec(&serde_json::json!({
  "version":5,
  "connections":s.connections,
  "show_complete":s.show_complete,
  "dark":s.dark,
  "remember_path":s.remember_path,
  "language":s.language,
  "speed_limiter_enabled":s.speed_limiter_enabled,
  "speed_limiter_always_start":s.speed_limiter_always_start,
  "speed_limit_kib":s.speed_limit_kib,
  "remember_limit":s.remember_limit,
  "remembered_limit":s.remembered_limit,
  "use_server_creation_date":s.use_server_creation_date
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
 let version=map.get("version").and_then(|v|v.as_u64()).ok_or_else(invalid)?;
 if !((version==1 && map.len()==5)||((version==2 || version==3) && map.len()==6)||(version==4 && (map.len()==10 || map.len()==11))||(version==5 && map.len()==12)){return Err(invalid())}
 let boolean=|key:&str|map.get(key).and_then(|v|v.as_bool()).ok_or_else(invalid);
 let stored_connections=map.get("connections").and_then(|v|v.as_u64()).and_then(|v|u8::try_from(v).ok()).ok_or_else(invalid)?;
 let connections=crate::transport::normalize_http_connection_choice(stored_connections).ok_or_else(invalid)?;
 // Version 1 settings predate localization; preserve all existing preferences.
 let stored_language=if version==1 {28} else {map.get("language").and_then(|v|v.as_u64()).and_then(|v|u8::try_from(v).ok()).ok_or_else(invalid)?};
 // Version 2 used the original 39-language order. Restore Farsi/Hebrew at stable v3-compatible indices.
 let language=if version==2 { match stored_language { 12 => 37, 21 => 38, 13..=20 => stored_language-1, 22..=38 => stored_language-2, _ => stored_language } } else if version==1 {28} else {stored_language};
 let (speed_limiter_enabled,speed_limiter_always_start,speed_limit_kib,remember_limit,remembered_limit)=if version<4 {(false,false,512,false,None)} else {
  let global=map.get("speed_limit_kib").and_then(|v|v.as_u64()).filter(|v|(1..=102_400).contains(v));
  let remembered=map.get("remembered_limit").and_then(|v|if v.is_null(){None}else{v.as_u64()}).filter(|v|(1024..=10_000_000*1024).contains(v));
  (global.is_some() && map.get("speed_limiter_enabled").and_then(|v|v.as_bool()).unwrap_or(false),map.get("speed_limiter_always_start").and_then(|v|v.as_bool()).unwrap_or(false),global.unwrap_or(512),map.get("remember_limit").and_then(|v|v.as_bool()).unwrap_or(false),remembered)
 };
 let use_server_creation_date=version>=5 && boolean("use_server_creation_date")?;
 let s=UserSettings{connections,show_complete:boolean("show_complete")?,dark:boolean("dark")?,remember_path:boolean("remember_path")?,language,speed_limiter_enabled,speed_limiter_always_start,speed_limit_kib,remember_limit,remembered_limit,use_server_creation_date};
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
  dark:(*APP).dark,remember_path:(*APP).remember_path,language:(*APP).language,
  speed_limiter_enabled:(*APP).speed_limiter_enabled,speed_limiter_always_start:(*APP).speed_limiter_always_start,speed_limit_kib:(*APP).speed_limit_kib,
  remember_limit:(*APP).remember_limit,remembered_limit:(*APP).remembered_limit,
  use_server_creation_date:(*APP).use_server_creation_date}
}
unsafe fn save_current_settings()->std::io::Result<()>{
 if (*APP).settings_blocked {
  return Err(std::io::Error::new(std::io::ErrorKind::InvalidData,"Configuracoes originais danificadas; arquivo preservado"))
 }
 write_user_settings(&(*APP).persistence_dir,active_user_settings())
}
fn parse_task_speed(text: &str) -> Option<u64> {
    text.trim().parse::<u64>().ok().filter(|n| (1..=10_000_000).contains(n)).map(|n| n * 1024)
}
unsafe fn save_speed_preferences(h: Hwnd, settings: UserSettings) -> bool {
    let result = if (*APP).settings_blocked {
        Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "Settings file preserved"))
    } else { write_user_settings(&(*APP).persistence_dir, settings) };
    if let Err(error) = result {
        MessageBoxW(h, wide(&ui_format("Erro ao salvar configuracoes: {e}", &[error.to_string()])).as_ptr(), wide("FlowDM").as_ptr(), 0x30);
        return false;
    }
    (*APP).speed_limiter_enabled = settings.speed_limiter_enabled;
    (*APP).speed_limiter_always_start = settings.speed_limiter_always_start;
    (*APP).speed_limit_kib = settings.speed_limit_kib;
    (*APP).remember_limit = settings.remember_limit;
    (*APP).remembered_limit = settings.remembered_limit;
    true
}
unsafe fn save_global_speed(h: Hwnd, enabled: bool, kib: u64) -> bool {
    save_speed_preferences(h, UserSettings { speed_limiter_enabled: enabled, speed_limit_kib: kib, ..active_user_settings() })
}
unsafe fn save_remembered_speed(h: Hwnd, enabled: bool, limit: Option<u64>) -> bool {
    save_speed_preferences(h, UserSettings { remember_limit: enabled, remembered_limit: limit, ..active_user_settings() })
}
unsafe fn restore_user_settings(){
 match read_user_settings(&(*APP).persistence_dir){
  Ok(None)=>{},
  Ok(Some(s))=>{
   (*APP).default_connections=s.connections;
   (*APP).show_complete=s.show_complete;
   (*APP).dark=s.dark;
   (*APP).remember_path=s.remember_path;
   (*APP).language=s.language;
   (*APP).speed_limiter_always_start=s.speed_limiter_always_start;
   (*APP).speed_limiter_enabled=s.speed_limiter_always_start;
   (*APP).speed_limit_kib=s.speed_limit_kib;
   (*APP).remember_limit=s.remember_limit;
   (*APP).remembered_limit=s.remembered_limit;
   (*APP).use_server_creation_date=s.use_server_creation_date;
  },
  Err(e)=>{(*APP).settings_error=Some(e.to_string());(*APP).settings_blocked=true;}
 }
}
#[cfg(test)]
mod settings_tests {
 #[test]
 fn site_credentials_are_protected_and_reopen() {
    let dir = std::env::temp_dir().join(format!("flowdm-sites-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    let values = vec![("https://example.test/private".into(), "fixture".into(), "fixture-secret".into())];
    super::save_site_credentials(&dir, &values).unwrap();
    assert!(super::read_site_credentials(&dir).unwrap() == values);
    assert!(!std::fs::read(dir.join("site-credentials.dat")).unwrap().windows(14).any(|w| w == b"fixture-secret"));
    super::save_site_credentials(&dir, &[]).unwrap();
    assert!(super::read_site_credentials(&dir).unwrap().is_empty());
    std::fs::remove_dir_all(dir).unwrap();
 }
 #[test]
 fn proxy_settings_reopen_and_password_is_protected() {
    let dir = std::env::temp_dir().join(format!("flowdm-proxy-{}-{:?}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    let prefs = crate::transport::DownloadProxy { mode: 2, host: "localhost".into(), port: "8080".into(), username: "fixture".into(), password: "test-secret".into(), http: true, https: true, bypass: "local.test".into() };
    super::save_download_proxy(&dir, &prefs).unwrap();
    let loaded = super::read_download_proxy(&dir).unwrap();
    assert_eq!(serde_json::to_vec(&loaded).unwrap(), serde_json::to_vec(&prefs).unwrap());
    assert!(!std::fs::read(dir.join("download-proxy.dat")).unwrap().windows(11).any(|w| w == b"test-secret"));
    std::fs::remove_dir_all(dir).unwrap();
 }
 use super::*;
 #[test]fn speed_settings_and_task_input(){
  let old=UserSettings::default();
  assert_eq!((old.speed_limiter_enabled,old.speed_limit_kib,old.remember_limit,old.remembered_limit),(false,512,false,None));
  for text in ["", "0", "abc", "-1", "10000001"] { assert_eq!(parse_task_speed(text),None); }
  assert_eq!(parse_task_speed("1"),Some(1024));
  assert_eq!(parse_task_speed("10000000"),Some(10_240_000_000));
  let enabled=UserSettings{speed_limiter_enabled:true,speed_limit_kib:123,remember_limit:true,remembered_limit:Some(4096),..old};
  assert_eq!(decode_settings(&encode_settings(enabled).unwrap()).unwrap(),enabled);
  assert_eq!(enabled.new_task_limit(),Some(4096));
  let disabled=UserSettings{speed_limiter_enabled:false,remember_limit:false,..enabled};
  assert_eq!(decode_settings(&encode_settings(disabled).unwrap()).unwrap(),disabled);
  assert_eq!(disabled.new_task_limit(),None);
  assert!(encode_settings(UserSettings{speed_limit_kib:0,..old}).is_err());
  let body=serde_json::to_vec(&serde_json::json!({"version":4,"connections":8,"show_complete":true,"dark":true,"remember_path":true,"language":28,"speed_limiter_enabled":true,"speed_limit_kib":0,"remember_limit":true,"remembered_limit":0})).unwrap();
  let mut bytes=SETTINGS_MAGIC.to_vec(); bytes.extend_from_slice(&(body.len() as u32).to_le_bytes()); bytes.extend_from_slice(ring::digest::digest(&ring::digest::SHA256,&body).as_ref()); bytes.extend_from_slice(&body);
  let repaired=decode_settings(&bytes).unwrap(); assert_eq!(repaired.speed_limit_kib,512); assert_eq!(repaired.remembered_limit,None);
 }
 #[test]fn fractional_global_limits_and_lifecycle(){
  assert_eq!(effective_rate_ratio(None,None,3),(0,1));
  assert_eq!(effective_rate_ratio(Some(10),None,3),(10,1));
  assert_eq!(effective_rate_ratio(None,Some(1024),3),(1024,3));
  assert_eq!(effective_rate_ratio(Some(100),Some(1024),3),(100,1));
  assert_eq!(effective_rate_ratio(Some(1000),Some(1024),3),(1024,3));
  assert_eq!(effective_rate_ratio(None,Some(1),3),(1,3));
  for active in [1,2,3,2,1,0] { assert_eq!(effective_rate_ratio(None,Some(1024),active),(1024,active.max(1))); }
 }
 #[test]fn defaults_roundtrip_and_bounds(){
  let defaults=UserSettings::default();
  assert_eq!(decode_settings(&encode_settings(defaults).unwrap()).unwrap(),defaults);
  for n in [1,2,4,8,16,32] {
   let set=UserSettings{connections:n,show_complete:false,dark:false,remember_path:false,language:28,..defaults};
   assert_eq!(decode_settings(&encode_settings(set).unwrap()).unwrap(),set)
  }
  for n in [0,3,6,20,21,22,24,31,33,255] {assert!(encode_settings(UserSettings{connections:n,..defaults}).is_err())}
 }
 #[test]fn legacy_connection_choices_migrate_down_without_increasing_the_saved_cap(){
  for (old, expected) in [(3,2),(6,4),(20,16)] {
   let body=serde_json::to_vec(&serde_json::json!({
    "version":3,"connections":old,"show_complete":true,"dark":true,
    "remember_path":true,"language":28
   })).unwrap();
   let digest=ring::digest::digest(&ring::digest::SHA256,&body);
   let mut data=Vec::new();
   data.extend_from_slice(SETTINGS_MAGIC);
   data.extend_from_slice(&(body.len() as u32).to_le_bytes());
   data.extend_from_slice(digest.as_ref());
   data.extend_from_slice(&body);
   assert_eq!(decode_settings(&data).unwrap().connections,expected);
  }
 }
 #[test]fn legacy_v1_settings_migrate_to_default_language(){
  let body=serde_json::to_vec(&serde_json::json!({
   "version":1,"connections":4,"show_complete":false,"dark":false,"remember_path":true
  })).unwrap();
  let digest=ring::digest::digest(&ring::digest::SHA256,&body);
  let mut data=Vec::new();
  data.extend_from_slice(SETTINGS_MAGIC);
  data.extend_from_slice(&(body.len() as u32).to_le_bytes());
  data.extend_from_slice(digest.as_ref());
  data.extend_from_slice(&body);
  let decoded=decode_settings(&data).unwrap();
  assert_eq!(decoded,UserSettings{connections:4,show_complete:false,dark:false,remember_path:true,language:28,..UserSettings::default()});
 }
 #[test]fn legacy_v2_language_indices_migrate_without_shifting_preferences(){
  for (old_language,new_language) in [(0,0),(1,1),(11,11),(12,37),(13,12),(20,19),(21,38),(22,20),(30,28),(38,36)] {
   let body=serde_json::to_vec(&serde_json::json!({
    "version":2,"connections":8,"show_complete":true,"dark":true,
    "remember_path":true,"language":old_language
   })).unwrap();
   let digest=ring::digest::digest(&ring::digest::SHA256,&body);
   let mut data=Vec::new();
   data.extend_from_slice(SETTINGS_MAGIC);
   data.extend_from_slice(&(body.len() as u32).to_le_bytes());
   data.extend_from_slice(digest.as_ref());
   data.extend_from_slice(&body);
   assert_eq!(decode_settings(&data).unwrap().language,new_language,
    "old language index {old_language}");
  }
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
  let a=UserSettings{connections:2,speed_limiter_enabled:true,speed_limit_kib:321,remember_limit:true,remembered_limit:Some(2048),use_server_creation_date:true,..UserSettings::default()};
  write_user_settings(&dir,a).unwrap();
  assert_eq!(read_user_settings(&dir).unwrap(),Some(a));
  let b=UserSettings{connections:4,show_complete:false,speed_limiter_enabled:false,remember_limit:false,..a};
  write_user_settings(&dir,b).unwrap();
  assert_eq!(read_user_settings(&dir).unwrap(),Some(b));
  std::fs::remove_dir_all(dir).unwrap();
 }
 #[test]fn temporary_folder_selection_is_saved_and_reopened(){
  let dir=std::env::temp_dir().join(format!("flowdm-temp-folder-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
  let selected=dir.join("selected-temp");
  assert_eq!(temporary_folder_path(&dir),dir.join("Temp"));
  save_temporary_folder(&dir,&selected).unwrap();
  assert_eq!(temporary_folder_path(&dir),selected);
  assert!(selected.is_dir());
  std::fs::remove_dir_all(dir).unwrap();
 }
 #[test]fn download_preferences_roundtrip_and_reopen(){
  let dir=std::env::temp_dir().join(format!("flowdm-download-options-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
  let prefs=DownloadPreferences{progress_start:3,progress_show_speed:false,progress_show_completion:true,progress_show_hide_buttons:false,start_show_confirmation:true,start_queue_only:true,ignore_partial_mtime:true,antivirus_executable:"C:\\scan\\scanner.exe".into(),antivirus_arguments:"--scan [File]".into()};
  write_download_preferences(&dir,&prefs).unwrap();assert_eq!(read_download_preferences(&dir).unwrap(),prefs);std::fs::remove_dir_all(dir).unwrap();
 }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct FontPreferences {
    family: String,
    size: i32,
    weight: i32,
    italic: bool,
    underline: bool,
    strikeout: bool,
}
impl Default for FontPreferences {
    fn default() -> Self {
        Self { family: "Segoe UI".into(), size: 10, weight: 400, italic: false, underline: false, strikeout: false }
    }
}
const FONT_MAGIC: &[u8; 8] = b"FLUXF010";
fn font_preferences_path(dir: &Path) -> PathBuf { dir.join("font-v1.dat") }
fn validate_font_preferences(p: &FontPreferences) -> std::io::Result<()> {
    if p.family.trim().is_empty() || p.family.encode_utf16().count() > 31 ||
        p.family.chars().any(|c| c.is_control()) || !(6..=32).contains(&p.size) ||
        !(100..=900).contains(&p.weight) {
        return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "Preferencias de fonte invalidas"));
    }
    Ok(())
}
fn encode_font_preferences(p: &FontPreferences) -> std::io::Result<Vec<u8>> {
    validate_font_preferences(p)?;
    let body = serde_json::to_vec(&serde_json::json!({
        "version": 1, "family": p.family, "size": p.size, "weight": p.weight,
        "italic": p.italic, "underline": p.underline, "strikeout": p.strikeout
    })).map_err(std::io::Error::other)?;
    let digest = ring::digest::digest(&ring::digest::SHA256, &body);
    let mut out = Vec::with_capacity(44 + body.len());
    out.extend_from_slice(FONT_MAGIC);
    out.extend_from_slice(&(body.len() as u32).to_le_bytes());
    out.extend_from_slice(digest.as_ref());
    out.extend_from_slice(&body);
    Ok(out)
}
fn decode_font_preferences(data: &[u8]) -> std::io::Result<FontPreferences> {
    let invalid = || std::io::Error::new(std::io::ErrorKind::InvalidData, "Preferencias de fonte invalidas ou alteradas");
    if data.len() < 46 || data.len() > 8192 || &data[..8] != FONT_MAGIC { return Err(invalid()); }
    let n = u32::from_le_bytes(data[8..12].try_into().unwrap()) as usize;
    if n + 44 != data.len() { return Err(invalid()); }
    let body = &data[44..];
    if ring::digest::digest(&ring::digest::SHA256, body).as_ref() != &data[12..44] { return Err(invalid()); }
    let value: serde_json::Value = serde_json::from_slice(body).map_err(|_| invalid())?;
    let map = value.as_object().ok_or_else(invalid)?;
    if map.len() != 7 || map.get("version").and_then(|v| v.as_u64()) != Some(1) { return Err(invalid()); }
    let family = map.get("family").and_then(|v| v.as_str()).ok_or_else(invalid)?.to_owned();
    let number = |key: &str| map.get(key).and_then(|v| v.as_i64()).and_then(|v| i32::try_from(v).ok()).ok_or_else(invalid);
    let boolean = |key: &str| map.get(key).and_then(|v| v.as_bool()).ok_or_else(invalid);
    let p = FontPreferences { family, size: number("size")?, weight: number("weight")?,
        italic: boolean("italic")?, underline: boolean("underline")?, strikeout: boolean("strikeout")? };
    validate_font_preferences(&p)?;
    Ok(p)
}
fn read_font_preferences(dir: &Path) -> std::io::Result<Option<FontPreferences>> {
    let path = font_preferences_path(dir);
    let size = match std::fs::metadata(&path) {
        Ok(m) => m.len(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    if size > 8192 { return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "Arquivo de fonte muito grande")); }
    decode_font_preferences(&std::fs::read(path)?).map(Some)
}
fn write_font_preferences(dir: &Path, p: &FontPreferences) -> std::io::Result<()> {
    let bytes = encode_font_preferences(p)?;
    std::fs::create_dir_all(dir)?;
    let temporary = dir.join("font-v1.dat.new");
    {
        use std::io::Write;
        let mut file = std::fs::OpenOptions::new().write(true).create(true).truncate(true).open(&temporary)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
    }
    #[link(name = "kernel32")]
    extern "system" { fn MoveFileExW(from: *const u16, to: *const u16, flags: u32) -> i32; }
    let target = font_preferences_path(dir);
    let from = wide(&temporary.to_string_lossy());
    let to = wide(&target.to_string_lossy());
    if unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), 0x1 | 0x8) } == 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(test)]
mod font_preferences_tests {
    use super::*;
    #[test]
    fn font_preferences_roundtrip_and_validation() {
        let p = FontPreferences { family: "Tahoma".into(), size: 8, weight: 700, italic: true, underline: false, strikeout: true };
        assert_eq!(decode_font_preferences(&encode_font_preferences(&p).unwrap()).unwrap(), p);
        let mut invalid = p.clone(); invalid.size = 40;
        assert!(encode_font_preferences(&invalid).is_err());
        invalid = p.clone(); invalid.family = "X".repeat(32);
        assert!(encode_font_preferences(&invalid).is_err());
    }
    #[test]
    fn font_preferences_checksum_and_file_roundtrip() {
        let p = FontPreferences::default();
        let mut bytes = encode_font_preferences(&p).unwrap();
        *bytes.last_mut().unwrap() ^= 1;
        assert!(decode_font_preferences(&bytes).is_err());
        let dir = std::env::temp_dir().join(format!("fluxodm-font-{}-{}", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        assert_eq!(read_font_preferences(&dir).unwrap(), None);
        write_font_preferences(&dir, &p).unwrap();
        assert_eq!(read_font_preferences(&dir).unwrap(), Some(p));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
