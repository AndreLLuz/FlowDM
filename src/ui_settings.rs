// User preferences are local to the FluxoDM-Chat sandbox, never Windows settings.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
struct UserSettings {
    connections:u8,
    show_complete:bool,
    dark:bool,
    remember_path:bool,
    language:u8,
}
impl Default for UserSettings {
 fn default()->Self{Self{connections:8,show_complete:true,dark:true,remember_path:true,language:28}}
}
const SETTINGS_MAGIC:&[u8;8]=b"FLUXOP10";
const SETTINGS_MAX:usize=8192;
fn settings_path(dir:&Path)->PathBuf{dir.join("options-v1.dat")}
fn settings_check(s:&UserSettings)->std::io::Result<()>{
 if crate::transport::HTTP_CONNECTION_CHOICES.contains(&s.connections) && (s.language as usize) < LANGUAGES.len(){Ok(())}
 else{Err(std::io::Error::new(std::io::ErrorKind::InvalidData,"Preferencia de conexoes ou idioma invalida"))}
}
fn encode_settings(s:UserSettings)->std::io::Result<Vec<u8>>{
 settings_check(&s)?;
 let json=serde_json::to_vec(&serde_json::json!({
  "version":3,
  "connections":s.connections,
  "show_complete":s.show_complete,
  "dark":s.dark,
  "remember_path":s.remember_path,
  "language":s.language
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
 if !((version==1 && map.len()==5)||((version==2 || version==3) && map.len()==6)){return Err(invalid())}
 let boolean=|key:&str|map.get(key).and_then(|v|v.as_bool()).ok_or_else(invalid);
 let stored_connections=map.get("connections").and_then(|v|v.as_u64()).and_then(|v|u8::try_from(v).ok()).ok_or_else(invalid)?;
 let connections=crate::transport::normalize_http_connection_choice(stored_connections).ok_or_else(invalid)?;
 // Version 1 settings predate localization; preserve all existing preferences.
 let stored_language=if version==1 {28} else {map.get("language").and_then(|v|v.as_u64()).and_then(|v|u8::try_from(v).ok()).ok_or_else(invalid)?};
 // Version 2 used the original 39-language order. Restore Farsi/Hebrew at stable v3-compatible indices.
 let language=if version==2 { match stored_language { 12 => 37, 21 => 38, 13..=20 => stored_language-1, 22..=38 => stored_language-2, _ => stored_language } } else if version==1 {28} else {stored_language};
 let s=UserSettings{connections,show_complete:boolean("show_complete")?,dark:boolean("dark")?,remember_path:boolean("remember_path")?,language};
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
  dark:(*APP).dark,remember_path:(*APP).remember_path,language:(*APP).language}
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
   (*APP).language=s.language;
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
  for n in [1,2,4,8,16,32] {
   let set=UserSettings{connections:n,show_complete:false,dark:false,remember_path:false,language:28};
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
  assert_eq!(decoded,UserSettings{connections:4,show_complete:false,dark:false,remember_path:true,language:28});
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
  let a=UserSettings{connections:2,..UserSettings::default()};
  write_user_settings(&dir,a).unwrap();
  assert_eq!(read_user_settings(&dir).unwrap(),Some(a));
  let b=UserSettings{connections:4,show_complete:false,..a};
  write_user_settings(&dir,b).unwrap();
  assert_eq!(read_user_settings(&dir).unwrap(),Some(b));
  std::fs::remove_dir_all(dir).unwrap();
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
