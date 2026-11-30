//! Explicit first-party API requests. This is not a generic MCP bridge.
use serde_json::{Value,json};
use url::Url;

pub fn endpoint(origin:&str)->Result<String,&'static str>{
    let mut url=Url::parse(origin.trim()).map_err(|_|"Invalid service URL.")?;
    if url.scheme()!="https" || url.host_str().is_none() || !url.username().is_empty()
        || url.password().is_some() || url.query().is_some() || url.fragment().is_some()
        || !matches!(url.path(),"/"|"/v12/client"|"/v12/client/"){
        return Err("Use an HTTPS service origin, not a token or arbitrary route.");
    }
    url.set_path("/v12/client");
    Ok(url.to_string())
}
pub fn valid_token(s:&str)->bool{(32..=512).contains(&s.len())&&s.bytes().all(|b|b.is_ascii_graphic())}
pub fn direct_jid(s:&str)->bool{s.len()<=128&&s.rsplit_once('@').is_some_and(|(u,d)|!u.is_empty()&&u.bytes().all(|b|b.is_ascii_digit())&&d=="s.whatsapp.net")}
pub fn uuid_from_bytes(mut bytes:[u8;16])->String{
    bytes[6]=(bytes[6]&0x0f)|0x40;bytes[8]=(bytes[8]&0x3f)|0x80;
    let h=bytes.iter().map(|b|format!("{b:02x}")).collect::<String>();
    format!("{}-{}-{}-{}-{}",&h[..8],&h[8..12],&h[12..16],&h[16..20],&h[20..])
}
#[derive(Clone,Debug)]
pub enum Operation {
    Session, Runtime, Voice, Outbound, AppleCalendar, GoogleCalendar, Activity,
    Policy(String), ReplyEvents(String), Pause(String), DraftOnly(String),
    StartCall{chat:String,objective:String,request_id:String},
    CallStatus(String), CallResult(String), EndCall(String),
    GoogleConnect, AppleProbe,
}
impl Operation{
    pub fn mutates(&self)->bool{matches!(self,Self::Pause(_)|Self::DraftOnly(_)|Self::StartCall{..}|Self::EndCall(_)|Self::GoogleConnect|Self::AppleProbe)}
    pub fn envelope(&self,owner:&str,confirmed:bool)->Result<Value,&'static str>{
        if owner.is_empty()||owner.len()>128||!owner.contains('@')||owner.chars().any(char::is_whitespace){
            return Err("No verified local WhatsApp identity.");
        }
        if self.mutates()&&!confirmed{return Err("Explicit confirmation required.")}
        let exact=|s:&str|if direct_jid(s){Ok(s.to_owned())}else{Err("Only exact phone-number chat identities are supported.")};
        let call_id=|s:&str|if !s.trim().is_empty()&&s.len()<=128{Ok(s.to_owned())}else{Err("Missing call ID.")};
        let (op,args)=match self{
            Self::Session=>("session",json!({})),Self::Runtime=>("runtime",json!({})),Self::Voice=>("voice",json!({})),Self::Outbound=>("outbound",json!({})),
            Self::AppleCalendar=>("apple_calendar",json!({})),Self::GoogleCalendar=>("google_calendar",json!({})),Self::Activity=>("activity",json!({"limit":30})),
            Self::Policy(j)=>("policy",json!({"chat_jid":exact(j)?})),Self::ReplyEvents(j)=>("reply_events",json!({"chat_jid":exact(j)?,"limit":20})),
            Self::Pause(j)=>("policy_update",json!({"chat_jid":exact(j)?,"changes":{"paused":true}})),
            Self::DraftOnly(j)=>("policy_update",json!({"chat_jid":exact(j)?,"changes":{"mode":"draft","paused":false,"allow_freeform":false}})),
            Self::StartCall{chat,objective,request_id}=>{
                if objective.trim().is_empty()||objective.len()>1000||request_id.len()!=36{return Err("An objective and a unique request ID are required.")}
                ("start_call",json!({"recipient":exact(chat)?,"objective":objective,"request_id":request_id,"max_duration_seconds":120}))
            },
            Self::CallStatus(id)=>("call_status",json!({"call_id":call_id(id)?})),
            Self::CallResult(id)=>("call_result",json!({"call_id":call_id(id)?})),
            Self::EndCall(id)=>("end_call",json!({"call_id":call_id(id)?})),
            Self::GoogleConnect=>("google_connect",json!({})),Self::AppleProbe=>("apple_probe",json!({})),
        };
        Ok(json!({"owner_jid":owner,"operation":op,"arguments":args,"confirmed":confirmed}))
    }
}
pub fn decode(v:Value)->Result<Value,&'static str>{
    if v["ok"]!=true{return Err("Service rejected the operation. Do not retry an uncertain call.")}
    v.get("data").cloned().ok_or("Malformed service response.")
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn https_only(){for x in ["http://localhost","https://u:p@host","https://host?key=x","https://host/mcp"]{assert!(endpoint(x).is_err());}assert_eq!(endpoint("https://example.test").unwrap(),"https://example.test/v12/client");}
    #[test]fn owner_required(){assert!(Operation::Runtime.envelope("",false).is_err());}
    #[test]fn writes_need_confirmation(){assert!(Operation::Pause("1@s.whatsapp.net".into()).envelope("2@s.whatsapp.net",false).is_err());}
    #[test]fn group_rejected(){assert!(Operation::Policy("1@g.us".into()).envelope("2@s.whatsapp.net",false).is_err());}
    #[test]fn pause_only(){let v=Operation::Pause("1@s.whatsapp.net".into()).envelope("2@s.whatsapp.net",true).unwrap();assert_eq!(v["arguments"]["changes"],json!({"paused":true}));}
    #[test]fn no_call_context_or_send(){let v=Operation::StartCall{chat:"1@s.whatsapp.net".into(),objective:"Ask for a time".into(),request_id:uuid_from_bytes([9;16])}.envelope("2@s.whatsapp.net",true).unwrap();assert_eq!(v["operation"],"start_call");assert!(v["arguments"].get("read_context").is_none());}
    #[test]fn unique_id_format(){assert_eq!(uuid_from_bytes([0;16]),"00000000-0000-4000-8000-000000000000");}
    #[test]fn reject_uncertain(){assert!(decode(json!({"ok":false})).is_err());assert!(decode(json!({"ok":true})).is_err());}
}
