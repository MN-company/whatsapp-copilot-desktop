//! Local non-secret Copilot preferences. Credentials are deliberately not
//! accepted by this module and are never written to browser storage or files.
use oxidezap_core::copilot_services::Profile;

pub fn load()->Profile{imp::read().map(|v|Profile::from_json(&v)).unwrap_or_default()}
pub fn remember_origin(origin:&str){
    let mut profile=load();
    let candidate=Profile::from_json(&serde_json::json!({"version":1,"origin":origin}).to_string());
    if let Some(origin)=candidate.origin{profile.origin=Some(origin);let _=imp::write(&profile.to_json());}
}
pub fn remember_model(model:&str){
    let mut profile=load();
    let candidate=Profile::from_json(&serde_json::json!({"version":1,"model":model}).to_string());
    if let Some(model)=candidate.model{profile.model=Some(model);let _=imp::write(&profile.to_json());}
}
#[cfg(target_family="wasm")]
mod imp{
    const KEY:&str="oxidezap.copilot.profile.v1";
    pub(super) fn read()->Option<String>{web_sys::window()?.local_storage().ok()??.get_item(KEY).ok()?}
    pub(super) fn write(value:&str)->Option<()>{web_sys::window()?.local_storage().ok()??.set_item(KEY,value).ok()}
}
#[cfg(not(target_family="wasm"))]
mod imp{
    use std::{io::Write as _,path::PathBuf};
    fn path()->Option<PathBuf>{Some(PathBuf::from(super::super::prefs::location()?).with_file_name("copilot-profile.json"))}
    pub(super) fn read()->Option<String>{
        let path=path()?;
        if std::fs::metadata(&path).ok()?.len()>4096{return None}
        std::fs::read_to_string(path).ok()
    }
    pub(super) fn write(value:&str)->Option<()>{
        let path=path()?;std::fs::create_dir_all(path.parent()?).ok()?;
        let temp=path.with_extension(format!("tmp-{}",std::process::id()));
        let mut file=std::fs::OpenOptions::new().write(true).create_new(true).open(&temp).ok()?;
        let result=(||{file.write_all(value.as_bytes()).ok()?;file.sync_all().ok()?;drop(file);std::fs::rename(&temp,&path).ok()})();// Only a complete document replaces the previous one.
        if result.is_none(){let _=std::fs::remove_file(&temp);}
        result
    }
}
