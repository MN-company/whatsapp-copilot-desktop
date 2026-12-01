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
    Session, Runtime, Voice, Outbound, AppleCalendar, GoogleCalendar, Activity, ProviderStatus,
    Recall{chat:String,query:String}, Stickers{query:String}, Draft{chat:String,instruction:String}, IncomingOffers(String), AnswerAi{chat:String,offer_id:String,objective:String},
    Policy(String), ReplyEvents(String), Pause(String), ConfigurePolicy{chat:String,scope:String,reply:Option<String>,expires:String,start:String,end:String,timezone:String},
    StartCall{chat:String,objective:String,request_id:String},
    CallStatus(String), CallResult(String), EndCall(String), CallRequest(String),
    GoogleConnect, AppleProbe,
}
impl Operation{
    pub fn mutates(&self)->bool{matches!(self,Self::Pause(_)|Self::ConfigurePolicy{..}|Self::StartCall{..}|Self::AnswerAi{..}|Self::EndCall(_)|Self::GoogleConnect|Self::AppleProbe)}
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
            Self::ProviderStatus=>("provider_status",json!({})),
            Self::Recall{chat,query}=>{if query.trim().is_empty()||query.len()>256{return Err("Memory query must be 1–256 bytes.")}("memory",json!({"chat_jid":exact(chat)?,"query":query,"limit":10}))},
            Self::Stickers{query}=>{if query.len()>256{return Err("Sticker query too long.")}("stickers",json!({"kind":"sticker","query":query,"limit":12}))},
            Self::Draft{chat,instruction}=>{if instruction.len()>2000{return Err("Instruction too long.")}("draft",json!({"recipient":exact(chat)?,"instruction":instruction}))},
            Self::IncomingOffers(chat)=>("incoming_offers",json!({"chat_jid":exact(chat)?})),
            Self::AnswerAi{chat,offer_id,objective}=>{if offer_id.is_empty()||offer_id.len()>256||objective.trim().is_empty()||objective.len()>1000{return Err("Invalid incoming call.")}("answer_ai",json!({"chat_jid":exact(chat)?,"offer_id":offer_id,"objective":objective}))},
            Self::Policy(j)=>("policy",json!({"chat_jid":exact(j)?})),Self::ReplyEvents(j)=>("reply_events",json!({"chat_jid":exact(j)?,"limit":20})),
            Self::Pause(j)=>("policy_update",json!({"chat_jid":exact(j)?,"changes":{"paused":true}})),
            Self::ConfigurePolicy{chat,scope,reply,expires,start,end,timezone}=>{
                let clock=|s:&str|s.len()==5&&s.as_bytes()[2]==b':'&&s.bytes().enumerate().all(|(i,b)|i==2||b.is_ascii_digit())&&s[..2].parse::<u8>().is_ok_and(|h|h<24)&&s[3..].parse::<u8>().is_ok_and(|m|m<60);
                if scope.trim().is_empty()||scope.len()>2000||!clock(start)||!clock(end)||start==end||timezone.trim().is_empty()||expires.trim().is_empty()||reply.as_ref().is_some_and(|s|s.trim().is_empty()||s.len()>1000){return Err("Specify scope, valid times, timezone, expiry and an exact reply for automatic mode.")}
                ("policy_update",json!({"chat_jid":exact(chat)?,"changes":{"mode":if reply.is_some(){"automatic"}else{"draft"},"paused":false,"scope":scope,"approved_replies":reply.iter().collect::<Vec<_>>(),"allow_freeform":false,"confirmed_by_user":true,"expires_at":expires,"active_window":{"start":start,"end":end,"timezone":timezone,"days":[1,2,3,4,5,6,7]}}}))
            },
            Self::StartCall{chat,objective,request_id}=>{
                if objective.trim().is_empty()||objective.len()>1000||request_id.len()!=36{return Err("An objective and a unique request ID are required.")}
                ("start_call",json!({"recipient":exact(chat)?,"objective":objective,"request_id":request_id,"max_duration_seconds":120}))
            },
            Self::CallRequest(id)=>("call_request",json!({"kind":"call","id":call_id(id)?})),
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
/// Non-secret preferences only. No account IDs, tokens, keys, or message data
/// can enter the serialized profile. Loading is never permission to connect.
#[derive(Clone,Debug,Default,PartialEq,Eq)]
pub struct Profile{pub origin:Option<String>,pub model:Option<String>}
impl Profile{
    pub fn from_json(raw:&str)->Self{
        if raw.len()>4096{return Self::default()}
        let Ok(value)=serde_json::from_str::<Value>(raw) else{return Self::default()};
        let Some(map)=value.as_object() else{return Self::default()};
        if map.keys().any(|k|!matches!(k.as_str(),"origin"|"model"|"version"))||value["version"]!=1{return Self::default()}
        let origin=value["origin"].as_str().and_then(|s|endpoint(s).ok()).and_then(|s|Url::parse(&s).ok()).map(|url|url.origin().ascii_serialization());
        let model=value["model"].as_str().filter(|s|s.starts_with("gemini-")&&s.len()<=100&&s.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'-'||b==b'.')).map(str::to_owned);
        Self{origin,model}
    }
    pub fn to_json(&self)->String{json!({"version":1,"origin":self.origin,"model":self.model}).to_string()}
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn profiles_never_accept_credentials_or_bad_origins(){let good=Profile::from_json(r#"{"version":1,"origin":"https://example.test/v12/client","model":"gemini-3.8-flash"}"#);assert_eq!(good.origin.as_deref(),Some("https://example.test"));assert_eq!(Profile::from_json(&good.to_json()),good);assert_eq!(Profile::from_json(r#"{"version":1,"origin":"https://example.test","token":"secret"}"#),Profile::default());assert!(Profile::from_json(r#"{"version":1,"origin":"http://example.test","model":"bad"}"#).origin.is_none());}
    #[test]fn https_only(){for x in ["http://localhost","https://u:p@host","https://host?key=x","https://host/mcp"]{assert!(endpoint(x).is_err());}assert_eq!(endpoint("https://example.test").unwrap(),"https://example.test/v12/client");}
    #[test]fn owner_required(){assert!(Operation::Runtime.envelope("",false).is_err());}
    #[test]fn writes_need_confirmation(){assert!(Operation::Pause("1@s.whatsapp.net".into()).envelope("2@s.whatsapp.net",false).is_err());}
    #[test]fn group_rejected(){assert!(Operation::Policy("1@g.us".into()).envelope("2@s.whatsapp.net",false).is_err());}
    #[test]fn pause_only(){let v=Operation::Pause("1@s.whatsapp.net".into()).envelope("2@s.whatsapp.net",true).unwrap();assert_eq!(v["arguments"]["changes"],json!({"paused":true}));}
    #[test]fn no_call_context_or_send(){let v=Operation::StartCall{chat:"1@s.whatsapp.net".into(),objective:"Ask for a time".into(),request_id:uuid_from_bytes([9;16])}.envelope("2@s.whatsapp.net",true).unwrap();assert_eq!(v["operation"],"start_call");assert!(v["arguments"].get("read_context").is_none());}
    #[test]fn policy_has_explicit_scope_and_window(){let op=Operation::ConfigurePolicy{chat:"1@s.whatsapp.net".into(),scope:"Office time".into(),reply:Some("Tomorrow".into()),expires:"2099-12-01T10:00:00Z".into(),start:"09:00".into(),end:"17:00".into(),timezone:"Europe/Rome".into()};let v=op.envelope("2@s.whatsapp.net",true).unwrap();assert_eq!(v["arguments"]["changes"]["allow_freeform"],false);assert_eq!(v["arguments"]["changes"]["confirmed_by_user"],true);assert_eq!(v["arguments"]["changes"]["active_window"]["start"],"09:00");}
    #[test]fn memory_is_exact_and_answer_requires_confirmation(){let owner="2@s.whatsapp.net";assert!(Operation::Recall{chat:"1@g.us".into(),query:"x".into()}.envelope(owner,false).is_err());assert!(Operation::AnswerAi{chat:"1@s.whatsapp.net".into(),offer_id:"offer".into(),objective:"Take a message".into()}.envelope(owner,false).is_err());let v=Operation::Stickers{query:"hello".into()}.envelope(owner,false).unwrap();assert_eq!(v["arguments"]["kind"],"sticker");}
    #[test]fn unique_id_format(){assert_eq!(uuid_from_bytes([0;16]),"00000000-0000-4000-8000-000000000000");}
    #[test]fn reject_uncertain(){assert!(decode(json!({"ok":false})).is_err());assert!(decode(json!({"ok":true})).is_err());}
}
