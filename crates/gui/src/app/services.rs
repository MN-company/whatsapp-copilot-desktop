//! First-party scoped service transport, independent of Gemini text mode.
use gpui::{AppContext as _, Context, Entity, WeakEntity, Window};
use gpui_component::input::InputState;
use oxidezap_core::copilot_services::{self as api, Operation};
use serde_json::Value;
use super::WhatsAppApp;

#[derive(Clone)]
struct Connection{endpoint:String,token:String,owner:String}
pub(super) struct Services {
    connection:Option<Connection>,
    url:Option<Entity<InputState>>,
    token:Option<Entity<InputState>>,
    epoch:u64,
    busy:bool,
    verified:bool,
    writes:bool,
    status:String,
    details:String,
    chat_details:Option<(String,String)>,
    policy_panel:Option<(String,Vec<Entity<InputState>>)>,
    pending_call:Option<(String,String)>,
    offers:Option<(String,Vec<(String,u64)>)>,
    private_target:Option<String>,
    consent:Option<String>,
    panel:Option<(String,Entity<InputState>)>,
    call:Option<(String,String)>,
    uncertain:bool,
}
impl Default for Services{
    fn default()->Self{Self{connection:None,url:None,token:None,epoch:0,busy:false,verified:false,writes:false,status:"Not connected".into(),details:String::new(),chat_details:None,policy_panel:None,pending_call:None,offers:None,private_target:None,consent:None,panel:None,call:None,uncertain:false}}
}
impl Services{pub(super) fn reset(&mut self){let epoch=self.epoch.wrapping_add(1);*self=Self::default();self.epoch=epoch;}}
impl WhatsAppApp{
    pub fn ensure_service_fields(&mut self,window:&mut Window,cx:&mut Context<Self>){
        if self.services.connection.is_some(){return}
        if self.services.url.is_none(){let remembered=crate::platform::copilot_profile::load().origin.unwrap_or_default();self.services.url=Some(cx.new(|cx|InputState::new(window,cx).placeholder("https://your-backend.example").default_value(remembered)));}
        if self.services.token.is_none(){self.services.token=Some(cx.new(|cx|InputState::new(window,cx).masked(true).placeholder("Dedicated client access token")));}
    }
    pub fn service_fields(&self)->Option<(&Entity<InputState>,&Entity<InputState>)>{Some((self.services.url.as_ref()?,self.services.token.as_ref()?))}
    pub fn service_status(&self)->&str{&self.services.status}
    pub fn service_details(&self)->&str{&self.services.details}
    pub fn service_busy(&self)->bool{self.services.busy}
    pub fn service_verified(&self)->bool{self.services.verified}
    pub fn service_writes(&self)->bool{self.services.verified&&self.services.writes}
    pub fn service_has_connection(&self)->bool{self.services.connection.is_some()}
    pub fn service_consent(&self)->Option<&str>{self.services.consent.as_deref()}
    pub fn connect_services(&mut self,cx:&mut Context<Self>){
        if self.services.busy{return}
        let Some((url,token))=self.service_fields() else{return};
        let raw=url.read(cx).value().trim().to_owned();
        let token=token.read(cx).value().trim().to_owned();
        let Some(owner)=self.account_jid().map(str::to_owned) else{self.services.status="Link your own WhatsApp account first.".into();cx.notify();return};
        let Ok(endpoint)=api::endpoint(&raw) else{self.services.status="Enter an HTTPS backend origin.".into();cx.notify();return};
        if !api::valid_token(&token){self.services.status="Enter the dedicated client token, not an operator/MCP token.".into();cx.notify();return}
        self.services.connection=Some(Connection{endpoint,token,owner});
        self.services.token=None;
        self.services.url=None;
        self.services.status="Checking backend identity…".into();
        self.remote_operation(Operation::Session,false,cx);
    }
    pub fn disconnect_services(&mut self,cx:&mut Context<Self>){
        // Disconnection does not cancel a server-side call.
        if self.services.call.is_some()||self.services.uncertain{
            self.notify_user("Check or end the outstanding call before disconnecting.",super::notices::Tone::Problem,cx);return
        }
        self.services.reset();cx.notify();
    }
    pub fn open_ai_call(&mut self,jid:&str,window:&mut Window,cx:&mut Context<Self>){
        if self.selected_chat_jid().as_deref()!=Some(jid)||self.is_own_number(jid){return}
        if !api::direct_jid(jid){self.notify_user("AI calls currently require a phone-number conversation.",super::notices::Tone::Problem,cx);return}
        if !self.service_verified(){self.open_copilot_settings(window,cx);return}
        if self.services.panel.as_ref().is_some_and(|(chat,_)|chat==jid){return}
        let input=cx.new(|cx|InputState::new(window,cx).placeholder("What should the AI ask or accomplish?"));
        self.services.panel=Some((jid.to_owned(),input));cx.notify();
    }
    pub fn ai_call_field(&self,jid:&str)->Option<&Entity<InputState>>{self.services.panel.as_ref().filter(|(chat,_)|chat==jid).map(|(_,input)|input)}
    pub fn ai_call_id(&self,jid:&str)->Option<&str>{self.services.call.as_ref().filter(|(chat,_)|chat==jid).map(|(_,id)|id.as_str())}
    pub fn ai_call_blocked(&self)->bool{self.services.call.is_some()||self.services.uncertain}
    pub fn ai_call_uncertain(&self)->bool{self.services.uncertain}
    pub fn close_ai_call(&mut self,jid:&str,cx:&mut Context<Self>){if self.services.panel.as_ref().is_some_and(|(chat,_)|chat==jid){self.services.panel=None;cx.notify();}}
    pub fn confirm_ai_call(&mut self,jid:&str,cx:&mut Context<Self>){
        if self.selected_chat_jid().as_deref()!=Some(jid)||self.is_own_number(jid)||!self.service_writes()||self.services.busy||self.ai_call_blocked(){return}
        let Some(input)=self.ai_call_field(jid) else{return};
        let objective=input.read(cx).value().trim().to_owned();
        if objective.is_empty()||objective.len()>1000{self.notify_user("Enter an objective of up to 1000 bytes.",super::notices::Tone::Problem,cx);return}
        let mut bytes=[0u8;16];if getrandom::fill(&mut bytes).is_err(){self.notify_user("Could not create a unique call request.",super::notices::Tone::Problem,cx);return}
        self.remote_operation(Operation::StartCall{chat:jid.into(),objective,request_id:api::uuid_from_bytes(bytes)},true,cx);
    }
    pub fn service_chat_details(&self,jid:&str)->Option<&str>{self.services.chat_details.as_ref().filter(|(chat,_)|chat==jid).map(|(_,text)|text.as_str())}
    pub fn open_policy_editor(&mut self,jid:&str,window:&mut Window,cx:&mut Context<Self>){
        if self.selected_chat_jid().as_deref()!=Some(jid)||!api::direct_jid(jid)||!self.service_verified(){return}
        let fields=[("Allowed subject or task",""),("Exact approved reply (leave empty for draft mode)",""),("Start HH:MM","09:00"),("End HH:MM","17:00"),("IANA timezone","UTC"),("Expires RFC3339 with offset","")].into_iter().map(|(label,value)|cx.new(|cx|InputState::new(window,cx).placeholder(label).default_value(value.to_owned()))).collect();
        self.services.policy_panel=Some((jid.into(),fields));cx.notify();
        self.remote_operation(Operation::Policy(jid.into()),false,cx);
    }
    pub fn policy_fields(&self,jid:&str)->Option<&[Entity<InputState>]>{self.services.policy_panel.as_ref().filter(|(chat,_)|chat==jid).map(|(_,fields)|fields.as_slice())}
    pub fn close_policy_editor(&mut self,jid:&str,cx:&mut Context<Self>){if self.policy_fields(jid).is_some(){self.services.policy_panel=None;cx.notify();}}
    pub fn save_policy_editor(&mut self,jid:&str,automatic:bool,cx:&mut Context<Self>){
        if self.selected_chat_jid().as_deref()!=Some(jid)||!self.service_writes(){return}
        let Some(fields)=self.policy_fields(jid) else{return};let v=fields.iter().map(|f|f.read(cx).value().trim().to_owned()).collect::<Vec<_>>();
        self.service_chat_action(jid,Operation::ConfigurePolicy{chat:jid.into(),scope:v[0].clone(),reply:automatic.then(||v[1].clone()),start:v[2].clone(),end:v[3].clone(),timezone:v[4].clone(),expires:v[5].clone()},true,cx);
    }
    pub fn check_ai_call_request(&mut self,jid:&str,cx:&mut Context<Self>){
        if let Some((chat,id))=self.services.pending_call.clone().filter(|(chat,_)|chat==jid){let _=chat;self.remote_operation(Operation::CallRequest(id),false,cx);}
    }
    pub fn service_chat_action(&mut self,jid:&str,op:Operation,confirmed:bool,cx:&mut Context<Self>){
        if self.selected_chat_jid().as_deref()==Some(jid){self.remote_operation(op,confirmed,cx)}
    }
    pub(super) fn remote_private_operation(&mut self,jid:String,op:Operation,cx:&mut Context<Self>){if self.services.busy{return}self.services.private_target=Some(jid);self.remote_operation(op,false,cx);}
    pub fn incoming_offers(&self,jid:&str)->&[(String,u64)]{self.services.offers.as_ref().filter(|(j,_)|j==jid).map(|(_,rows)|rows.as_slice()).unwrap_or(&[])}
    pub fn answer_incoming_ai(&mut self,jid:&str,id:&str,cx:&mut Context<Self>){if self.selected_chat_jid().as_deref()!=Some(jid)||self.ai_call_blocked()||!self.service_writes()||self.services.busy||!self.incoming_offers(jid).iter().any(|(offer,_)|offer==id){return}self.remote_operation(Operation::AnswerAi{chat:jid.into(),offer_id:id.into(),objective:"Identify yourself as AI, ask what the caller needs, take a message without making promises or disclosing private information.".into()},true,cx);}
    pub fn remote_operation(&mut self,operation:Operation,confirmed:bool,cx:&mut Context<Self>){
        if self.services.busy{return}
        let Some(connection)=self.services.connection.clone() else{return};
        if self.account_jid()!=Some(connection.owner.as_str()) {self.services.reset();cx.notify();return}
        if !matches!(operation,Operation::Session)&&!self.services.verified{return}
        if operation.mutates()&&!self.service_writes(){return}
        let private=self.services.private_target.take();
        let target=match &operation{Operation::Policy(j)|Operation::ReplyEvents(j)|Operation::Pause(j)|Operation::IncomingOffers(j)=>Some(j.clone()),Operation::AnswerAi{chat,..}=>Some(chat.clone()),Operation::ConfigurePolicy{chat,..}|Operation::StartCall{chat,..}=>Some(chat.clone()),Operation::CallRequest(_)=>self.services.pending_call.as_ref().map(|(j,_)|j.clone()),Operation::CallStatus(_)|Operation::CallResult(_)|Operation::EndCall(_)=>self.services.call.as_ref().map(|(j,_)|j.clone()),_=>None};
        let body=match operation.envelope(&connection.owner,confirmed){Ok(v)=>v,Err(e)=>{if let Some(j)=private{self.set_private_service_result(j,e.into(),false,cx);}self.services.details=e.into();if let Some(j)=target{self.services.chat_details=Some((j,e.into()));}cx.notify();return}};
        if let Operation::StartCall{chat,request_id,..}=&operation{self.services.pending_call=Some((chat.clone(),request_id.clone()));}
        if let Some(j)=target.as_ref(){self.services.chat_details=Some((j.clone(),"Request in progress…".into()));}
        let epoch=self.services.epoch;
        self.services.busy=true;
        self.services.details="Request in progress…".into();cx.notify();
        #[cfg(not(target_family="wasm"))]
        let waiting=cx.background_executor().spawn(async move{oxidezap_core::copilot_http::service_request(&connection.endpoint,&connection.token,&body)});
        #[cfg(target_family="wasm")]
        let waiting=async move{web_service(&connection.endpoint,&connection.token,&body).await};
        cx.spawn(async move|entity:WeakEntity<Self>,cx|{
            let result=waiting.await;
            let _=entity.update(cx,|app,cx|{
                if app.services.epoch!=epoch{return}
                app.services.busy=false;
                match result{
                    Ok(data)=>{
                        if matches!(operation,Operation::Session){
                            app.services.verified=data["identity_verified"]==true&&data["contract"]==1;
                            app.services.writes=app.services.verified&&data["writes_enabled"]==true;
                            if app.services.verified {if let Some(c)=app.services.connection.as_ref(){crate::platform::copilot_profile::remember_origin(&c.endpoint);}}else{app.services.connection=None;}
                            app.services.status=if app.services.verified {if data["connected"]==true{"Identity verified · backend online"}else{"Identity verified · backend offline"}}else{"Identity verification failed"}.into();
                        }
                        if let Operation::IncomingOffers(chat)=&operation{let rows=data["offers"].as_array().into_iter().flatten().filter_map(|v|Some((v["id"].as_str()?.to_owned(),v["remaining_seconds"].as_u64()?))).collect();app.services.offers=Some((chat.clone(),rows));}
                        if let Operation::AnswerAi{chat,..}|Operation::StartCall{chat,..}=&operation{
                            if let Some(id)=data["call_id"].as_str().filter(|s|!s.is_empty()){
                                app.services.call=Some((chat.clone(),id.into()));app.services.pending_call=None;app.services.uncertain=false;
                            }else{app.services.uncertain=true;}
                        }
                        if matches!(operation,Operation::CallRequest(_)){
                            if let Some(id)=data.pointer("/operation/remote_id").and_then(Value::as_str).filter(|s|!s.is_empty()){
                                if let Some((chat,_))=app.services.pending_call.take(){app.services.call=Some((chat,id.into()));app.services.uncertain=false;}
                            }
                        }
                        if matches!(operation,Operation::CallStatus(_)|Operation::CallResult(_)){
                            let state=data.pointer("/call/state").or_else(||data.get("state")).and_then(Value::as_str);
                            if state.is_some_and(|s|matches!(s,"ended"|"duration_limit"|"failed"|"rejected"|"missed"|"completed")){app.services.call=None;}
                        }
                        if matches!(operation,Operation::GoogleConnect){
                            app.services.consent=data["authorization_url"].as_str().filter(|s|s.starts_with("https://accounts.google.com/o/oauth2/v2/auth?")).map(str::to_owned);
                        }
                        if let Some(j)=private.as_ref(){let text=summarize(&operation,&data);let draft=matches!(operation,Operation::Draft{..})&&data["draft"].as_str().is_some_and(|s|!s.trim().is_empty())&&data["sent"]==false;app.set_private_service_result(j.clone(),text,draft,cx);}
                        app.services.details=if private.is_some(){"Private result returned to its conversation.".into()}else{summarize(&operation,&data)};
                        if let Some(j)=target.as_ref(){app.services.chat_details=Some((j.clone(),app.services.details.clone()));}
                    }
                    Err(e)=>{
                        if matches!(operation,Operation::Session){app.services.connection=None;app.services.verified=false;app.services.writes=false;app.services.status="Connection failed".into();}
                        if matches!(operation,Operation::StartCall{..}|Operation::AnswerAi{..}){app.services.uncertain=true;}
                        if let Some(j)=private.as_ref(){app.set_private_service_result(j.clone(),e.into(),false,cx);}
                        app.services.details=e.into();
                        if let Some(j)=target.as_ref(){app.services.chat_details=Some((j.clone(),e.into()));}
                    }
                }
                cx.notify();
            });
        }).detach();
    }
}
fn summarize(op:&Operation,v:&Value)->String{
    let flag=|name:&str|match v[name].as_bool(){Some(true)=>"yes",Some(false)=>"no",None=>"unknown"};
    let field=|name:&str|v[name].as_str().unwrap_or("unknown").to_owned();
    match op{
        Operation::ProviderStatus=>format!("Gemini configured: {} · model: {} · semantic enabled: {} · reserved requests: {}. Configuration is not provider verification.",flag("configured"),field("model"),flag("semantic_enabled"),v["usage"]["reserved_provider_requests"]),
        Operation::Recall{..}=>{let mut items=v["records"].as_array().into_iter().flatten().filter_map(|r|r.pointer("/data/text").and_then(Value::as_str)).map(|s|s.chars().take(500).collect::<String>()).collect::<Vec<_>>();if items.is_empty(){items.push("No matching confirmed memory.".into())}format!("Private memory · {} search · incomplete history\n{}",field("search"),items.join("\n• "))},
        Operation::Stickers{..}=>{let items=v["records"].as_array().into_iter().flatten().filter_map(|r|r.pointer("/data/description").and_then(Value::as_str).map(|s|format!("{} · indexed: {}",s.chars().take(300).collect::<String>(),r["indexed"]))).collect::<Vec<_>>();format!("Private sticker library · {} · no automatic send\n{}",field("mode"),if items.is_empty(){"No matching stickers.".into()}else{items.join("\n• ")})},
        Operation::Draft{..}=>v["draft"].as_str().filter(|_|v["sent"]==false).unwrap_or("No usable draft returned.").to_owned(),
        Operation::IncomingOffers(_)=>format!("{} pending offer(s). Refresh to check current availability.",v["offers"].as_array().map(Vec::len).unwrap_or(0)),
        Operation::AnswerAi{..}=>format!("Incoming AI call: {} · media verified: {}",field("state"),flag("media_verified")),
        Operation::Session=>format!("Identity verified: {} · writes enabled: {}",flag("identity_verified"),flag("writes_enabled")),
        Operation::Runtime=>format!("{} · {} tools · production ready: {} · MCP parity: {}",field("backend_release"),v["catalog_count"],flag("production_ready"),flag("mcp_parity")),
        Operation::Voice=>format!("Voice enabled: {} · paired: {} · media verified: {}",flag("enabled"),flag("paired"),flag("live_call_verified")),
        Operation::Outbound=>format!("Outbound pause: {} · writes enabled: {}",flag("paused"),flag("writes_enabled")),
        Operation::AppleCalendar|Operation::AppleProbe=>format!("iCloud configured: {} · live verified: {} · calendars: {}",flag("configured"),flag("live_verified"),v["calendar_count"]),
        Operation::GoogleCalendar=>format!("Google Calendar configured: {} · connected: {} · provider verified: {}",flag("configured"),flag("connected"),flag("provider_verified")),
        Operation::GoogleConnect=>"Complete consent with Google; the service is not connected until the callback succeeds.".into(),
        Operation::Activity=>v["events"].as_array().map(|rows|rows.iter().take(30).map(|r|format!("{} · {} · {}",r["created_ms"],r["kind"].as_str().unwrap_or("event"),r["state"].as_str().unwrap_or("unknown"))).collect::<Vec<_>>().join("\n")).unwrap_or_else(||"Activity unavailable".into()),
        Operation::Policy(_)|Operation::Pause(_)|Operation::ConfigurePolicy{..}=>format!("Mode: {} · paused: {} · worker enabled: {} · expiry: {}",field("mode"),flag("paused"),flag("automatic_worker_enabled"),v["expires_at"]),
        Operation::StartCall{..}=>format!("Call offer: {} · media verified: {}. An offer is not an answered call.",field("state"),flag("media_verified")),
        Operation::CallStatus(_)|Operation::CallResult(_)=>format!("Call state: {} · media verified: {}",v.pointer("/call/state").or_else(||v.get("state")).and_then(Value::as_str).unwrap_or("unknown"),flag("media_verified")),
        Operation::CallRequest(_)=>format!("Dispatch state: {}. If unknown, no automatic retry.",v.pointer("/operation/state").and_then(Value::as_str).unwrap_or("unknown")),
        Operation::EndCall(_)=>"Termination requested; check call status to verify.".into(),
        Operation::ReplyEvents(_)=>format!("{} events returned. No new message was sent by this request.",v["events"].as_array().map(Vec::len).unwrap_or(0)),
    }
}
#[cfg(target_family="wasm")]
async fn web_service(endpoint:&str,token:&str,body:&Value)->Result<Value,&'static str>{
    use wasm_bindgen::{JsCast as _,JsValue};use wasm_bindgen_futures::JsFuture;
    use web_sys::{Request,RequestInit,RequestMode,RequestRedirect,RequestCredentials,RequestCache,Response};
    let fetch=async{
        let window=web_sys::window().ok_or("Browser unavailable.")?;
        let init=RequestInit::new();init.set_method("POST");init.set_mode(RequestMode::Cors);init.set_redirect(RequestRedirect::Error);init.set_credentials(RequestCredentials::Omit);init.set_cache(RequestCache::NoStore);init.set_body(&JsValue::from_str(&body.to_string()));
        let request=Request::new_with_str_and_init(endpoint,&init).map_err(|_|"Invalid service request.")?;
        request.headers().set("Content-Type","application/json").map_err(|_|"Invalid header.")?;
        request.headers().set("Authorization",&format!("Bearer {token}")).map_err(|_|"Invalid access token.")?;
        let response:Response=JsFuture::from(window.fetch_with_request(&request)).await.map_err(|_|"Service unavailable; check configured origin. No automatic retry.")?.dyn_into().map_err(|_|"Invalid service response.")?;
        if !response.ok(){return Err("Service refused request; check credentials and permissions. No automatic retry.")}
        let text=JsFuture::from(response.text().map_err(|_|"Response unavailable.")?).await.map_err(|_|"Response unavailable.")?.as_string().ok_or("Invalid response.")?;
        if text.len()>512*1024{return Err("Service response too large.")}
        api::decode(serde_json::from_str(&text).map_err(|_|"Malformed service response.")?)
    };
    crate::platform::with_timeout(fetch,std::time::Duration::from_secs(60)).await.unwrap_or(Err("Request timed out. Check status before any retry."))
}
